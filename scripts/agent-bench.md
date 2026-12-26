# Comparing coding agents

Run from the repository root with Node 22 or newer. This offline scorer works with Prometheus, Mistral Vibe, OpenCode and Pi. It creates a separate temporary project per task. It never runs generated code or contacts a model. Each agent still uses its own configured provider.

Use the same machine, exact model build, provider, quantization, context size, temperature and reasoning effort. Record those choices in one identical model label for all runs. Warm up once. Use a fresh chat with memory, web and optional integrations off for each task. Keep file access inside the test folder. Allow file edits only. Use the same permissions, no shell execution and no hints or follow-ups.

```sh
node scripts/agent-bench.mjs --self-test
node scripts/agent-bench.mjs "Prometheus 1.24.0" "model and settings"
node scripts/agent-bench.mjs "Mistral Vibe version" "model and settings"
node scripts/agent-bench.mjs "OpenCode version" "model and settings"
node scripts/agent-bench.mjs "Pi version" "model and settings"
node scripts/agent-bench.mjs --compare agent-bench-*.json
```

Replace the example labels with real versions. If the shell does not expand wildcards, give the individual report paths. Include a Prometheus 1.23.0 run for a baseline. Repeat three times, rotating agent order, and compare the median for each agent. Leave an unsupported model or unavailable agent unscored.

Each run covers a multi-file change, an ambiguous edit, a search near the end of long lines, and following an import. Copy the exact prompt. Start the timer immediately before sending. Stop at completion or five minutes, whichever comes first. The timer includes user reaction time. Record interruptions separately and discard interrupted runs. Inspect the changes before removing test folders.

The summary reports fully completed tasks out of four, correct target files out of five, tasks with unintended changes, and total elapsed seconds. The scorer compares complete text with normalized CRLF endings. It counts extra files, including agent-created metadata, as unintended changes. This measures small, tightly specified maintenance tasks. It does not measure general coding quality. Keep the result JSON outside the test folders.
