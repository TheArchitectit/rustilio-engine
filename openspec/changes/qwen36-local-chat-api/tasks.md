- [x] Pin the first API subset to Strata's tagged non-streaming request and response sources.
- [x] Add local protocol handling and stop/error fixture tests.
- [x] Independently verify a real no-thinking packed input and loopback response.
- [x] Keep the cumulative import and local regression gates separate from deployment.
- [ ] Exercise the documented `serve-qwen36 <complete-gguf> <tokenizer.json>` whole-file CLI startup end to end on a complete digest-verified model file; until then it is an unexercised surface, not acceptance evidence.
- [ ] Keep test doubles only for fail-closed, refusal, negative or error-boundary cases (D-REV-2); replace any double standing in for a success path with the real packed-model route.
- [ ] Add a GET models route beside the chat route, answering before the body policy and behind the existing local-client guard.
- [ ] List the bound model id with the OpenAI list object without opening a backend.
- [ ] Answer one model by id and a stable model_not_found client error for anything else.
- [ ] Refuse non-GET methods with method_not_allowed advertising Allow: GET.
- [ ] Extend the loopback suite with the route matrix and a zero-backend assertion.
- [ ] Remove the fixed 64 KiB chat body cap; bound the accepted body by the served context and update the admission contract, limits manifest and tests.
- [ ] Accept any positive max_tokens or max_completion_tokens that fits the remaining context, name the context in the refusal, and advertise the served context on GET /v1/models.
- [ ] Serve connections on worker threads with one inference at a time behind a mutex so the control routes answer during generation.
- [ ] Answer a second concurrent inference request with the documented retryable overload class instead of an unanswered connection; prove the next request succeeds after the overload.
- [ ] Extend the loopback suite: a body above the old cap is accepted, the context bound is enforced, /v1/models answers during an in-flight generation, and the overload is retryable.
- [ ] Record evidence rows and open gaps for the context-bounded budgets and the responsive control plane.


## P0 correction follow-up — qwen36-local-chat-api-07

- [ ] 4.1 Split qwen36-local-chat-api-02 by moving both dated corrections into existing scenarios; preserve the original id, SHALL behavior, and owner.


## Requirement split follow-up — qwen36-local-chat-api-07

- [ ] 5.1 Split qwen36-local-chat-api-02 by moving dated corrections into scenarios; preserve its existing owner, id and SHALL behavior.
