# Gramdy

Grammarly + Handy: press a global hotkey, grab the selected text in any app, fix its English grammar with a local model, and paste the result back.

## Status
Early exploration. Planned phases:
1. Prototype: selection capture + grammar action, local model via an OpenAI-compatible server.
2. Embedded local inference (GECToR / CoEdIT / small LLM), CPU with optional GPU.
3. Diff overlay (accept/reject) and polish.

## Reference
Hotkey, paste and tray engine adapted from [Handy](https://github.com/cjpais/Handy) (MIT). A local clone lives in `../../public/Handy`.
