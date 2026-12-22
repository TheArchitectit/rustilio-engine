// Exercise the installed official JavaScript SDK, without credentials or proxies.
const assert = require('node:assert/strict');
const path = require('node:path');
const { createRequire } = require('node:module');
const [, , portRaw, mode, root] = process.argv;
const localRequire = createRequire(path.join(root, 'package.json'));
const OpenAI = localRequire('openai');
const lock = localRequire('./package-lock.json');
assert.equal(lock.packages['node_modules/openai'].version, '7.80.0');
assert.equal(lock.packages['node_modules/openai'].integrity, 'sha512-rC8hHxlGzmoMkXXA9W+2yGTvUev4tc4BxdFJA5y7Lv0PSP3r/4Smdok/acY2qD9W4kGMjteNaQzBIDHxLBkuUg==');
const port = Number(portRaw);
assert(Number.isInteger(port) && port >= 1 && port <= 65_535);
const model = 'qwen3.6-35b-a3b';
const baseURL = `http://127.0.0.1:${port}/v1`;
const client = new OpenAI({
  baseURL, apiKey: 'loopback-test-only', maxRetries: 0, timeout: 15_000,
  fetch: (input, init) => {
    assert(new URL(input).href.startsWith(`${baseURL}/`));
    return fetch(input, {...init, redirect: 'error'});
  },
});
const request = (text, budget, options = {}) => client.chat.completions.create({
  model, messages: [{ role: 'user', content: text }], max_completion_tokens: budget, ...options,
});
function usage(value, prompt, answer) {
  assert.equal(value.prompt_tokens, prompt);
  assert.equal(value.completion_tokens, answer);
  assert.equal(value.total_tokens, prompt + answer);
}
async function jsonChat() {
  const result = await request('ok', 1);
  assert.equal(result.model, model);
  assert.equal(result.object, 'chat.completion');
  assert(result.id.startsWith('chatcmpl-') && result.created > 0);
  assert.equal(result.choices.length, 1);
  assert.equal(result.choices[0].message.role, 'assistant');
  assert.equal(result.choices[0].message.content, 'Hello');
  assert.equal(result.choices[0].finish_reason, 'length');
  usage(result.usage, 2, 1);
  console.log('JavaScript JSON Hello, 2+1 tokens');
}
async function streamed(split) {
  const result = await request('ok', 2, {stream: true, ...(split ? {stream_options: {include_usage: true}} : {})});
  const chunks = [];
  for await (const chunk of result) chunks.push(chunk);
  const [role, ...rest] = chunks;
  assert.equal(role.model, model);
  assert.equal(role.object, 'chat.completion.chunk');
  assert(role.id.startsWith('chatcmpl-') && role.created > 0);
  for (const chunk of rest) for (const field of ['id', 'created', 'model', 'object']) assert.equal(chunk[field], role[field]);
  assert.deepEqual(role.choices, [{index: 0, delta: {role: 'assistant', content: ''}, finish_reason: null}]);
  const footer = split ? rest.pop() : rest.at(-1);
  if (split) assert.deepEqual(footer.choices, []);
  const finish = rest.pop();
  if (split) assert.equal(finish.usage, undefined);
  assert.deepEqual(finish.choices, [{index: 0, delta: {}, finish_reason: 'length'}]);
  assert.deepEqual(rest.map(c => c.choices[0].delta.content), ['Hello', '!']);
  assert(rest.every(c => c.choices.length === 1 && c.choices[0].finish_reason === null));
  usage(footer.usage, 2, 2);
  console.log(`JavaScript SSE Hello!, 2+2 tokens, split_usage=${split}`);
}
async function fails() {
  await assert.rejects(request('ok', 1, {model: 'not-loaded'}), error => error instanceof OpenAI.NotFoundError && error.status === 404 && error.code === 'model_not_found');
  const got = [];
  const stream = await request('late fault', 2, {stream: true});
  await assert.rejects(async () => {for await (const chunk of stream) got.push(chunk);}, error => error instanceof OpenAI.APIError && error.code === 'inference_failed');
  assert.equal(got.length, 2);
  assert.equal(got[1].choices[0].delta.content, 'Hello');
  assert(got.every(c => c.choices[0].finish_reason === null && c.usage === undefined));
  await assert.rejects(request('early fault', 2, {stream: true}), error => error instanceof OpenAI.InternalServerError && error.status === 503 && error.code === 'inference_failed');
  console.log('JavaScript raises on 404, interrupted SSE and pre-stream 503');
}
async function main() {
  assert.equal(mode, 'fixture');
  await jsonChat();
  await streamed(true);
  await streamed(false);
  await fails();
  await jsonChat();
}
main().catch(error => { console.error(error); process.exitCode = 1; });
