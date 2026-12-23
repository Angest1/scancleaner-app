# Agent CLI quirks

Facts learned while orchestrating phases with several agent CLIs. Check the entry for a CLI before launching it; add an entry, with the date it was observed, when a new quirk costs time. Versions drift: re-check a quirk when the CLI is updated.

## Gemini CLI / Antigravity (`agy`)

- Non-interactive run: `agy -p "<prompt>" --model <model> --output-format json`. The model name already fixes the reasoning effort for "-high" or "-medium" variants. Passing `--effort` as well conflicts with it.
- `agy usage` can hang with no output. Give it a timeout (for example 30 s) and do not block a phase on it.
- A quota stop returns `RESOURCE_EXHAUSTED (code 429)` with `"status":"ERROR"` in the JSON. The reset time is in the error text. Partial work stays in the tree and may not compile.
- Resume an interrupted run with `--conversation <conversation_id>`. The id is in the JSON output.
- A full backend phase takes about 30 minutes. Several long phases in a row can exhaust the individual quota.

## Codex CLI (`codex exec`)

- Non-interactive run: `codex exec -m <model> -c model_reasoning_effort=<low|medium|high> -C <repo> -o <last-message-file> - < prompt.md`, in the background, with stdout and stderr to a log.
- On a quota stop the exit code is 1 and the error, with its reset time, is in the log (stderr). The `-o` file then holds whatever the agent was reading, not a summary. Never take it as the phase report.
- Retry once after the reported reset time. If the limit hits again in the next window, move the work (rule 6 of the multi-agent section).

## Claude Code sessions started by an orchestrator

- A sub-session's completion notice goes only to the session that started it. A new orchestrator session does not receive it. It must find the running sessions, read their transcripts and ask them to report to it.
- Starting a session can be refused on a turn that the user did not start (for example over a remote connection). Ask the user to request it in their own message.
- A message sent to a busy session is queued until its current turn ends. Do not count on it stopping a running job immediately.
- A sub-session's turn-end notice is cut to about 4000 characters. Read the handoff and validation report it wrote for the rest (observed 2026-12-22).
- Over a remote connection, `start_session` is refused on any turn the user did not start. Prepare the parameters and launch on the user's next message (multi-agent rule 19).

## Shared machine

- Every CLI compiles with its own environment, so build output grows quickly (see `.agents/skills/machine-budget`, OPS-06.4 and OPS-06.5).
- Visual agents on a small machine may skip lint and tests for lack of RAM and say so: the orchestrator runs them (multi-agent rule 20).

## Shells on Windows

- Git Bash rewrites arguments that look like POSIX paths (`campo=/ruta` becomes `campo=C:/Program Files/Git/ruta`), including `curl --data` values. Set `MSYS_NO_PATHCONV=1` for that command; any value disables the conversion, so unset it instead of setting it to 0.
- `python -I - <<EOF` can trip the `py` launcher's shebang detection when the heredoc mentions another interpreter. Write the script to a `.py` file in the scratchpad and run that.
- `open(path, 'w', newline='\n')` raises after truncating the file. Write to `path + '.nuevo'` and `os.replace` it (OPS-04.17).
