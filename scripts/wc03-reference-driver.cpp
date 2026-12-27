// WC-03 reference driver over llama.cpp (CPU only). Greedy, exact token ids out.
// Usage:
//   wc03_ref tokenize <model> <textfile> <out.json>
//   wc03_ref gen <model> <textfile> <max_new> <ctx> <stop_ids_csv> <out.json>
#include "llama.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <fstream>
#include <sstream>
#include <string>
#include <vector>

static std::string read_file(const char * path) {
    std::ifstream f(path, std::ios::binary);
    if (!f) { fprintf(stderr, "cannot read %s\n", path); exit(2); }
    std::stringstream ss; ss << f.rdbuf(); return ss.str();
}

static double ms_since(std::chrono::steady_clock::time_point t0) {
    return std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t0).count();
}

static std::string json_escape(const std::string & s) {
    std::string o;
    for (unsigned char c : s) {
        switch (c) {
            case '"': o += "\\\""; break;
            case '\\': o += "\\\\"; break;
            case '\n': o += "\\n"; break;
            case '\r': o += "\\r"; break;
            case '\t': o += "\\t"; break;
            default:
                if (c < 0x20) { char b[8]; snprintf(b, sizeof b, "\\u%04x", c); o += b; }
                else o += (char) c;
        }
    }
    return o;
}

static std::string ids_json(const std::vector<llama_token> & v) {
    std::string o = "[";
    for (size_t i = 0; i < v.size(); ++i) { if (i) o += ","; o += std::to_string(v[i]); }
    return o + "]";
}

static std::vector<llama_token> tokenize(const llama_vocab * vocab, const std::string & text) {
    int n = -llama_tokenize(vocab, text.data(), (int32_t) text.size(), nullptr, 0, false, true);
    std::vector<llama_token> toks(n);
    int m = llama_tokenize(vocab, text.data(), (int32_t) text.size(), toks.data(), n, false, true);
    if (m < 0) { fprintf(stderr, "tokenize failed\n"); exit(2); }
    toks.resize(m);
    return toks;
}

int main(int argc, char ** argv) {
    if (argc < 4) { fprintf(stderr, "usage\n"); return 2; }
    const std::string mode = argv[1];
    const char * model_path = argv[2];

    llama_backend_init();
    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;

    llama_model * model = llama_model_load_from_file(model_path, mp);
    if (!model) { fprintf(stderr, "load failed\n"); return 3; }
    const llama_vocab * vocab = llama_model_get_vocab(model);
    const llama_token eos = llama_vocab_eos(vocab);

    if (mode == "tokenize") {
        std::string text = read_file(argv[3]);
        auto toks = tokenize(vocab, text);
        std::ofstream o(argv[4]);
        o << "{\"eos\":" << eos << ",\"ids\":" << ids_json(toks) << "}\n";
        return 0;
    }
    if (mode != "gen") { fprintf(stderr, "bad mode\n"); return 2; }

    std::string text = read_file(argv[3]);
    const int max_new = atoi(argv[4]);
    const int n_ctx   = atoi(argv[5]);
    std::vector<llama_token> stops;
    {
        std::string csv = argv[6];
        std::stringstream ss(csv); std::string item;
        while (std::getline(ss, item, ',')) if (!item.empty()) stops.push_back(atoi(item.c_str()));
    }

    llama_context_params cp = llama_context_default_params();
    cp.n_ctx = n_ctx;
    cp.n_batch = 2048;
    cp.n_ubatch = 512;
    cp.n_threads = 16;
    cp.n_threads_batch = 16;
    llama_context * ctx = llama_init_from_model(model, cp);
    if (!ctx) { fprintf(stderr, "ctx failed\n"); return 3; }
    llama_set_n_threads(ctx, 16, 16);

    auto prompt = tokenize(vocab, text);
    const int n_prompt = (int) prompt.size();

    const auto t_start = std::chrono::steady_clock::now();
    const auto t_pre0 = std::chrono::steady_clock::now();
    const int chunk = cp.n_batch;
    for (int off = 0; off < n_prompt; off += chunk) {
        const int n = std::min(chunk, n_prompt - off);
        llama_batch batch = llama_batch_init(n, 0, 1);
        for (int i = 0; i < n; ++i) {
            const int idx = off + i;
            batch.token[i]    = prompt[idx];
            batch.pos[i]      = idx;
            batch.n_seq_id[i] = 1;
            batch.seq_id[i][0] = 0;
            batch.logits[i]   = (idx == n_prompt - 1);
        }
        batch.n_tokens = n;
        if (llama_decode(ctx, batch) != 0) { fprintf(stderr, "prefill decode failed\n"); return 4; }
        llama_batch_free(batch);
    }
    const double prefill_ms = ms_since(t_pre0);

    llama_sampler * smpl = llama_sampler_init_greedy();

    struct Step { llama_token id; double top1; double ms; };
    std::vector<Step> steps;
    std::string why = "cap";
    double first_ms = -1;
    double decode_sum = 0;

    int pos = n_prompt;
    int last_idx = (n_prompt - 1) % chunk;
    for (int n = 0; n < max_new; ++n) {
        const auto t0 = std::chrono::steady_clock::now();
        const llama_token id = llama_sampler_sample(smpl, ctx, last_idx);
        const float * logits = llama_get_logits_ith(ctx, last_idx);
        double top1 = 0;
        if (logits) {
            top1 = logits[0];
            for (int v = 1; v < llama_vocab_n_tokens(vocab); ++v) if (logits[v] > top1) top1 = logits[v];
        }
        if (first_ms < 0) first_ms = ms_since(t_start);
        bool stop = (id == eos);
        for (auto s : stops) if (id == s) stop = true;
        if (stop) { why = (id == eos) ? "eos" : "stop"; steps.push_back({id, top1, 0}); break; }

        // emit and feed back
        llama_token one = id;
        llama_batch b = llama_batch_init(1, 0, 1);
        b.token[0] = one; b.pos[0] = pos; b.n_seq_id[0] = 1; b.seq_id[0][0] = 0; b.logits[0] = 1;
        b.n_tokens = 1;
        const auto td0 = std::chrono::steady_clock::now();
        if (llama_decode(ctx, b) != 0) { fprintf(stderr, "decode failed at %d\n", n); return 4; }
        const double dt = ms_since(td0);
        decode_sum += dt;
        llama_batch_free(b);
        steps.push_back({id, top1, dt});
        last_idx = 0;
        pos += 1;
    }
    const double total_ms = ms_since(t_start);

    std::string gen_text;
    std::vector<llama_token> gen_ids;
    const size_t n_emit = (why == "cap") ? steps.size() : (steps.empty() ? 0 : steps.size() - 1);
    for (size_t i = 0; i < n_emit; ++i) {
        auto & s = steps[i];
        char buf[256];
        int m = llama_token_to_piece(vocab, s.id, buf, sizeof buf, 0, true);
        if (m > 0) gen_text.append(buf, m);
        gen_ids.push_back(s.id);
    }
    const long stop_token = (why == "cap" || steps.empty()) ? -1 : (long) steps.back().id;

    std::ofstream o(argv[7]);
    o << "{\"mode\":\"llama.cpp-cpu\",\"eos\":" << eos << ",\"n_ctx\":" << n_ctx
      << ",\"max_new\":" << max_new
      << ",\"prompt_ids\":" << ids_json(prompt)
      << ",\"n_prompt\":" << n_prompt
      << ",\"stop_reason\":\"" << why << "\""
      << ",\"stop_token\":" << stop_token
      << ",\"generated_ids\":" << ids_json(gen_ids)
      << ",\"generated_text\":\"" << json_escape(gen_text) << "\""
      << ",\"prefill_ms\":" << prefill_ms
      << ",\"ttft_ms\":" << (first_ms < 0 ? 0 : first_ms)
      << ",\"decode_ms\":[";
    bool first = true;
    for (auto & s : steps) {
        if (s.ms == 0) continue;
        if (!first) o << ",";
        o << s.ms; first = false;
    }
    o << "],\"step_top1\":[";
    for (size_t i = 0; i < steps.size(); ++i) { if (i) o << ","; o << "[" << steps[i].id << "," << steps[i].top1 << "]"; }
    o << "],\"decode_sum_ms\":" << decode_sum
      << ",\"total_ms\":" << total_ms << "}\n";

    llama_sampler_free(smpl);
    llama_free(ctx);
    llama_model_free(model);
    llama_backend_free();
    return 0;
}
