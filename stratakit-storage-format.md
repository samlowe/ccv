# Strata session storage format

This document describes the on-disk format Strata uses to persist a coding-agent
session, and how to parse it. It is written to be self-contained: a parser (for
example, a standalone viewer of coding-agent sessions) can be implemented from
this document alone, without access to the Strata source.

It covers:

- Where session files live and how they are named.
- The line-oriented JSONL record format and the tree structure it encodes.
- Every record `kind` and the exact shape of its payload.
- The `meta` sidecar fields (model, plan state, provider-resume tokens, subagent links).
- The `index.json` catalogue cache.
- How to reconstruct a linear transcript for display, including branching.

Unless stated otherwise, all JSON is UTF-8 and all field names are literal.

---

## 1. Storage location and file naming

Sessions are **not** stored in the project's git repository. They live in a
per-machine state directory, grouped by the working directory (project root)
they belong to:

```
~/.stratacode/
  workdirs/
    <encoded-workdir>/
      sessions/
        <YYYYMMDD-HHMMSS>_<nanoid8>.jsonl    # one file per session
        index.json                            # rebuildable catalogue cache
```

Details:

- **Home root.** Defaults to `~/.stratacode`. Overridable via the
  `STRATACODE_HOME` environment variable (used in tests). A parser that is
  pointed directly at a `sessions/` directory or a single `.jsonl` file does not
  need to know the root.
- **`<encoded-workdir>`.** The project's absolute, symlink-resolved path,
  URL-percent-encoded with **no** safe characters (every reserved and
  non-alphanumeric byte, including `/`, is `%`-escaped). To recover the original
  path, URL-unquote the directory name. Example: `/home/user/proj` →
  `%2Fhome%2Fuser%2Fproj`.
- **`<YYYYMMDD-HHMMSS>`.** Local-time start timestamp of the session, e.g.
  `20260613-160009`. Filenames sort lexicographically by start time.
- **`<nanoid8>`.** An 8-character random [nanoid](https://github.com/ai/nanoid)
  suffix disambiguating same-second starts. The default nanoid alphabet is
  `A-Za-z0-9_-`.
- **Session id.** The full filename stem, e.g. `20260613-160009_aB3xZq7k`. This
  is the value used everywhere a `session_id` is referenced (including
  `index.json` keys and subagent parent links).
- **Extension.** Always `.jsonl`. Any other file in `sessions/` (notably
  `index.json`) is not a session.

---

## 2. File format: line-delimited JSON (JSONL)

Each session file is **JSONL** (newline-delimited JSON): one independent JSON
object per line, terminated by `\n`. Files are append-only during a live
session and are intended to be human-readable.

A robust parser should:

- Read line by line; **strip** surrounding whitespace.
- **Skip blank lines.**
- **Skip lines that fail to parse as JSON** rather than aborting (the reference
  implementation tolerates partial/corrupt trailing lines).
- Not assume the file ends with a newline.

There are exactly **two kinds of lines**:

### 2.1 Node lines (the common case)

A node line is a JSON object representing one entry in the conversation tree.
Its top-level shape is:

```jsonc
{
  "id": "string",              // unique entry id (nanoid, 21 chars, default alphabet)
  "parent_id": "string|null",  // id of the parent node, or null for the root
  "ts": "string",              // ISO 8601 timestamp, UTC, e.g. "2026-06-13T16:00:09.123456+00:00"
  "kind": "string",            // one of the NodeKind values (see §3)
  "entry": { ... },            // the typed payload (see §4); shape depends on "kind"
  "meta": { ... }              // OPTIONAL sidecar metadata (see §5); absent when empty
}
```

Notes for parsers:

- `meta` is **omitted entirely** when it would be empty. Treat a missing `meta`
  as `{}`.
- `parent_id` is `null` for the first/root node. Otherwise it points at the
  `id` of another node in the **same** file.
- `ts` is produced by Python's `datetime.isoformat()` in UTC, so it always
  carries an offset (`+00:00`). Parse defensively: older/edge rows may have an
  empty string.
- `id` equals the `entry.entry_id` of the payload (they are the same value).

### 2.2 Leaf-pointer control lines

A control line records which node is the session's **current leaf** (the tip of
the active branch). Its shape is exactly:

```json
{"__leaf__": "<entry_id>"}
```

Semantics:

- It is **not** a conversation entry. It carries no `id`/`kind`/`entry`. Detect
  it by the presence of the `__leaf__` key and skip it for transcript purposes.
- The **last** `__leaf__` line whose target id exists in the file wins. It may
  point at any node, not necessarily the lexically last one (this is how
  rewind/fork move the active tip backwards).
- If **no** `__leaf__` line is present, the current leaf is the **last node
  line** in the file. (During normal appends every new node also becomes the
  leaf, so an explicit `__leaf__` line is only written when the tip is moved
  without appending — e.g. rewind.)

---

## 3. Record kinds (`kind`)

The `kind` field is one of five string values. (The same set is the entry-type
enum on the payload's `entry_type` field — they always agree.)

| `kind`                | Meaning                                                        |
|-----------------------|----------------------------------------------------------------|
| `system_instruction`  | A system prompt / instruction injected into the context.       |
| `user_message`        | A message from the user (or a synthesized user-role message).  |
| `model_response`      | The assistant's response: text, reasoning, and/or tool calls.  |
| `tool_result`         | The result of executing one tool call.                         |
| `summarization`       | A metadata-only marker that context compaction occurred.       |

A parser should treat any unrecognized `kind` defensively (skip or render as
unknown) to stay forward-compatible.

---

## 4. Entry payloads (`entry`)

Every `entry` object shares three base fields and then adds kind-specific
fields. The base fields:

```jsonc
{
  "entry_type": "string",   // duplicates the line "kind" (see §3)
  "importance": 0,          // integer 0–10; relevance hint used for compaction
  "entry_id": "string"      // duplicates the line "id"
}
```

`importance` is an internal heuristic (higher = more likely to be retained
through summarization). Typical defaults: system instruction 10, user message 5,
tool result 5, model response 3, summarization 0. A viewer can ignore it.

The kind-specific additions follow.

### 4.1 `system_instruction`

```jsonc
{
  "entry_type": "system_instruction",
  "importance": 10,
  "entry_id": "...",
  "text": "string"          // the instruction body
}
```

### 4.2 `user_message`

```jsonc
{
  "entry_type": "user_message",
  "importance": 5,
  "entry_id": "...",
  "text": "string"          // the user's message body
}
```

Per-message context (model, agent name, etc.) is **not** in `entry`; it lives in
the line-level `meta` (see §5.2). This is the only kind that carries that extra
meta.

### 4.3 `model_response`

```jsonc
{
  "entry_type": "model_response",
  "importance": 3,
  "entry_id": "...",
  "text": "string",                 // the assistant's visible text (may be "")
  "thoughts": ["string", ...],      // reasoning/thinking segments; often empty
  "tool_calls": [ ToolCall, ... ],  // tool invocations requested this turn; often empty
  "provider_content": { ... }       // OPTIONAL; present only when set
}
```

- A `model_response` is persisted only if it has non-empty `text` **or** at
  least one tool call, so an entry will always carry something renderable.
- `thoughts` is a list of strings (chain-of-thought / reasoning segments
  surfaced by the provider). It may be empty.
- `provider_content` is an opaque provider-specific blob retained for exact
  round-tripping/resume. A viewer can ignore it; **do not** assume a schema.

**`ToolCall` shape** (used here and inside `tool_result`):

```jsonc
{
  "name": "string",         // tool name, possibly namespaced "namespace:tool"
  "args": { ... },          // JSON object of arguments passed to the tool
  "call_id": "string"       // OPTIONAL provider-assigned id; present only when set
}
```

- `name` may include a provider namespace prefix (e.g. `functions:read_file`).
  The display name is everything after the first `:` (e.g. `read_file`); if
  there is no `:`, the whole string is the display name.
- `call_id` links a `model_response` tool call to its matching `tool_result`.
  It is optional and provider-dependent; do not rely on it always being present
  (see §7 for the robust pairing strategy).

### 4.4 `tool_result`

```jsonc
{
  "entry_type": "tool_result",
  "importance": 5,
  "entry_id": "...",
  "tool_call": ToolCall | null,   // the call this is the result of (may be null)
  "result": <any>                  // JSON-serializable result; shape is tool-specific
}
```

- `tool_call` is the same `ToolCall` shape as §4.3 (or `null` in rare cases).
  Use its `name`/`call_id` to associate the result with the originating
  `model_response` tool call.
- `result` is arbitrary JSON: it may be a string, number, object, array, etc.,
  depending on the tool. **Do not** assume a fixed schema. Render generically
  (e.g. pretty-printed JSON) with tool-specific handling layered on top if
  desired.

**Cancelled tool calls.** When a tool call is cancelled client-side, `result`
takes this canonical shape:

```json
{
  "error": "Tool call was cancelled.",
  "_stratakit_meta": { "synthetic_cancelled_tool_call": true }
}
```

Detect a synthetic cancellation by checking for
`result._stratakit_meta.synthetic_cancelled_tool_call === true`. The
`_stratakit_meta` key is internal bookkeeping; a viewer can surface it as a
"cancelled" badge and otherwise hide the marker.

### 4.5 `summarization`

A metadata-only marker emitted when the running context is compacted
(summarized). It is **not** part of the model-visible transcript; the
human-readable summary itself appears as the **`user_message` immediately
following** this marker (typically prefixed with something like
`[Context Summary]`).

```jsonc
{
  "entry_type": "summarization",
  "importance": 0,
  "entry_id": "...",
  "pre_summary_last_entry_id": "string|null",  // entry_id of the last pre-summary entry
  "summarization_count": 1                       // 1-based index of this compaction in the session
}
```

- `pre_summary_last_entry_id` is the id of the entry that ended the
  pre-summary context (used to chain tree edges across the boundary). May be
  `null` if the context was empty.
- `summarization_count` increments each time the session is compacted.

A viewer can render this as a divider ("context summarized") between the
pre-summary turns and the summary message that follows.

---

## 5. `meta` sidecar

`meta` is an optional object on each **node line** (not on the `entry`). It
holds runtime state captured at append time. When empty it is omitted from the
line — treat missing as `{}`. All keys are optional; parse defensively.

### 5.1 Keys that may appear on any node

```jsonc
"meta": {
  "plan_items": [ ... ],          // snapshot of the live plan/todo list at this point
  "summarization_count": 0,       // live compaction counter at this point
  "provider_resume": { ... }      // OPTIONAL; see §5.3. Only on turn-final model_response / summarization
}
```

- **`plan_items`** is a snapshot of the agent's plan/checklist state as it stood
  when this entry was written. It is a list; element shape is plan-feature
  specific (commonly objects with a task/description and a status). A viewer may
  render the latest non-empty snapshot as the current plan. Treat element schema
  as loosely-typed.
- **`summarization_count`** mirrors the live compaction counter (same value the
  next `summarization` marker will carry). Useful for grouping turns by
  compaction epoch.

### 5.2 Extra keys on `user_message` nodes

When `kind == "user_message"`, `meta` additionally carries the per-message
configuration in effect for that turn:

```jsonc
"meta": {
  "model": "string",            // model name, e.g. "claude-opus-4-8"
  "thinking_level": "string",   // reasoning/thinking level (e.g. "high")
  "service_tier": "string",     // provider service tier
  "approval_mode": "string",    // tool-approval mode in effect
  "enable_workspace": false,    // bool: workspace feature flag
  "agent_name": "string",       // agent profile name; "" for raw system-prompt sessions
  "meta_schema": 1              // meta schema version (see §8)
}
```

These let a viewer label each user turn with the model/agent that handled it.
`agent_name` is an empty string (not absent) for sessions started from a raw
system prompt.

### 5.3 `provider_resume`

Present only on **turn-final** entries — a `model_response` with **no**
outstanding tool calls, or a `summarization` marker. It stores the provider's
opaque session-continuation token so the conversation can be resumed against the
provider API.

```json
"provider_resume": {
  "provider": "string",   // provider registry key, e.g. "anthropic"
  "model": "string",      // model name captured at this point
  "token": "string"       // opaque provider session-state id
}
```

A viewer generally does not need this, but it is useful to know that the
**most recent** `provider_resume` on a branch (scanning from leaf toward root,
stopping at the last `summarization` marker) is the one Strata would use to
resume. All three string fields must be present for the entry to be valid; treat
a malformed `provider_resume` as absent.

### 5.4 Subagent linkage keys

When a session was spawned as a **subagent** of another session, its
`user_message` nodes carry these `meta` keys (captured from the first subagent
turn):

```jsonc
"meta": {
  "session_kind": "subagent",        // marks this as a subagent session
  "subagent_id": "string",           // id of this subagent
  "parent_session_id": "string",     // session_id of the spawning session
  "parent_call_id": "string",        // the parent's tool call_id that spawned this
  "parent_tool_name": "string",      // the parent tool that spawned it (e.g. "Task")
  "agent_name": "string",            // the subagent's agent profile name
  "model": "string"                  // model handling this subagent turn
}
```

Use these to reconstruct a parent→child session tree across files. A normal
(top-level) session has no `session_kind` key.

---

## 6. The tree structure

The nodes in a file form a **tree**, not a flat list, linked by `parent_id`:

- The **root** node has `parent_id == null`.
- Every other node's `parent_id` is the `id` of another node in the same file.
- During linear conversation the tree is a single chain (each node's parent is
  the previous one).
- **Branches** appear when the user *rewinds* (moves the leaf back to an earlier
  node and continues) or *forks*. After a rewind, new nodes are appended as
  children of the rewind target, so that target now has **multiple children**.
  Only `user_message` and `summarization` nodes are valid rewind/fork anchors.
- The **current leaf** (active tip) is given by the last valid `__leaf__`
  control line, or the last node line if there is none (see §2.2).

To find the children of a node, scan all nodes for those whose `parent_id`
equals that node's `id`. To pick the "newest" child when several exist, compare
their `ts` strings (ISO 8601 sorts lexicographically by time).

---

## 7. Reconstructing a transcript for display

The canonical "what the conversation looked like" is the **path from the root to
the current leaf**. Algorithm:

1. Parse all node lines into a map `id -> node`. Track the current leaf id per
   §2.2 (last valid `__leaf__`, else last node).
2. Walk **parent links** from the leaf back to the root: start at the leaf,
   repeatedly follow `parent_id`, collecting nodes, until `parent_id` is `null`
   or missing. Guard against cycles (stop if you revisit an id).
3. **Reverse** the collected list to get root → leaf order. This is the active
   transcript.

To render each node:

- `system_instruction` → system text (often collapsed/hidden in viewers).
- `user_message` → a user bubble with `entry.text`; optionally label it with
  `meta.model` / `meta.agent_name`.
- `model_response` → assistant text (`entry.text`), optional reasoning
  (`entry.thoughts`), and a list of requested tool calls (`entry.tool_calls`).
- `tool_result` → the result of a tool call; pair it to its originating call.
- `summarization` → a "context compacted" divider; the following
  `user_message` is the summary itself.

**Pairing tool calls with results.** Within the root→leaf path, a
`model_response` lists one or more `tool_calls`; the corresponding `tool_result`
nodes follow it. Match a result to a call by:

1. `call_id` equality when both sides have one (most reliable); otherwise
2. tool `name` equality combined with document order (results follow their call,
   in order).

If you only want the active conversation, the parent-walk above already excludes
abandoned branches. To render the **full tree** (e.g. to show rewind branches),
keep all nodes and draw edges by `parent_id`.

### Displayable kinds

For a clean transcript, the live UI shows `user_message`, `model_response`, and
`tool_result` nodes. `system_instruction` and `summarization` are usually
folded away or shown as dividers; include them as needed for your viewer.

---

## 8. The `index.json` catalogue

`sessions/index.json` is a **rebuildable cache** that summarizes every session
in the directory for fast listing/pickers. It is **not authoritative** — the
`.jsonl` files are the source of truth, and the index can be regenerated by
scanning them. A parser may use `index.json` for a quick listing but should be
prepared for it to be missing, stale, or absent of fields (in which case, scan
the `.jsonl` files directly).

Top-level shape: a JSON object keyed by `session_id`, each value a summary:

```jsonc
{
  "20260613-160009_aB3xZq7k": {
    "session_id": "20260613-160009_aB3xZq7k",
    "title": "string",                 // first ~60 chars of the first user message
    "created_ts": 1750000000.0,        // unix seconds; from the first entry's ts
    "last_activity_ts": 1750000900.0,  // unix seconds; from the last entry's ts
    "leaf_id": "string|null",          // current leaf entry id
    "entry_count": 12,                 // number of node lines (excludes __leaf__ lines)

    // Catalogue-only fields (cannot be derived from JSONL alone; may be null):
    "last_turn_tokens": 1234,
    "session_total_tokens": 56789,
    "session_token_breakdown": {       // see below; may be null
      "input_tokens": 0,
      "output_tokens": 0,
      "cache_creation_input_tokens": 0,
      "cache_read_input_tokens": 0,
      "model_calls": 0
    },

    // Subagent linkage (null for top-level sessions):
    "session_kind": "subagent|null",
    "subagent_id": "string|null",
    "parent_session_id": "string|null",
    "parent_call_id": "string|null",
    "parent_tool_name": "string|null",
    "agent_name": "string|null",

    // Most recently used model on this session:
    "last_used_model": "string|null"
  }
}
```

Notes:

- **`title`** is derived from the first `user_message`: its `entry.text`,
  truncated to 60 characters with newlines collapsed to spaces. Falls back to
  `Session <session_id>` when there is no user message.
- **`created_ts` / `last_activity_ts`** are Unix-epoch seconds (floats),
  converted from the first and last node `ts` strings.
- **`entry_count`** counts node lines only (control `__leaf__` lines excluded).
- **Token fields** (`last_turn_tokens`, `session_total_tokens`,
  `session_token_breakdown`) cannot be recovered from the JSONL and are only
  present if a prior index preserved them. `session_token_breakdown` uses the
  `TokenTotals` buckets shown above; all buckets default to `0` and unknown keys
  are ignored. Note `total = input_tokens + output_tokens` (cache buckets are
  already included within `input_tokens` and are tracked separately for pricing,
  so do not add them again).
- The file is written indented (2 spaces) via an atomic temp-file rename.

A typical viewer lists sessions sorted by `last_activity_ts` descending (newest
first).

---

## 9. Versioning and forward compatibility

- There is **no file-level format version** marker on the JSONL. Detection is
  structural (presence of `__leaf__`, recognized `kind` values, etc.).
- **`meta.meta_schema`** (currently `1`) versions the `user_message` meta block.
  Legacy rows may omit it; treat a missing `meta_schema` as schema `0`.
- The format is designed to be **additive and tolerant**: parsers should ignore
  unknown top-level keys, unknown `meta` keys, unknown `entry` keys, and unknown
  `kind`/`entry_type` values, and should tolerate missing optional fields. The
  reference reader silently skips unparseable lines and missing-field rows rather
  than failing.

Recommended parser defaults:

| Situation                                   | Behavior                                  |
|---------------------------------------------|-------------------------------------------|
| Blank line                                  | Skip.                                      |
| Line fails JSON parse                       | Skip (don't abort the file).              |
| `__leaf__` key present                      | Treat as leaf pointer, not an entry.      |
| Unknown `kind` / `entry_type`               | Skip or render as "unknown".              |
| Missing `meta`                              | Treat as `{}`.                            |
| `parent_id` points at a missing node        | Stop the parent-walk there.               |
| No `__leaf__` line                          | Leaf = last node line.                    |
| Malformed `provider_resume`                 | Treat as absent.                          |

---

## 10. Worked example

A short two-turn session with one tool call. (Real lines are single-line JSON;
they are wrapped here for readability. Whitespace within a line is not
significant.)

```jsonl
{"id":"Vp1","parent_id":null,"ts":"2026-06-13T16:00:09.100000+00:00","kind":"system_instruction","entry":{"entry_type":"system_instruction","importance":10,"entry_id":"Vp1","text":"You are a helpful coding agent."},"meta":{"plan_items":[],"summarization_count":0}}
{"id":"Vp2","parent_id":"Vp1","ts":"2026-06-13T16:00:12.500000+00:00","kind":"user_message","entry":{"entry_type":"user_message","importance":5,"entry_id":"Vp2","text":"What files are in the repo root?"},"meta":{"plan_items":[],"summarization_count":0,"model":"claude-opus-4-8","thinking_level":"high","service_tier":"default","approval_mode":"auto","enable_workspace":false,"agent_name":"","meta_schema":1}}
{"id":"Vp3","parent_id":"Vp2","ts":"2026-06-13T16:00:14.000000+00:00","kind":"model_response","entry":{"entry_type":"model_response","importance":3,"entry_id":"Vp3","text":"Let me list the directory.","thoughts":[],"tool_calls":[{"name":"functions:list_dir","args":{"path":"."},"call_id":"call_abc"}]},"meta":{"plan_items":[],"summarization_count":0}}
{"id":"Vp4","parent_id":"Vp3","ts":"2026-06-13T16:00:14.300000+00:00","kind":"tool_result","entry":{"entry_type":"tool_result","importance":5,"entry_id":"Vp4","tool_call":{"name":"functions:list_dir","args":{"path":"."},"call_id":"call_abc"},"result":["README.md","pyproject.toml","src"]},"meta":{"plan_items":[],"summarization_count":0}}
{"id":"Vp5","parent_id":"Vp4","ts":"2026-06-13T16:00:16.000000+00:00","kind":"model_response","entry":{"entry_type":"model_response","importance":3,"entry_id":"Vp5","text":"The root contains README.md, pyproject.toml, and src/.","thoughts":[],"tool_calls":[]},"meta":{"plan_items":[],"summarization_count":0,"provider_resume":{"provider":"anthropic","model":"claude-opus-4-8","token":"resp_xyz789"}}}
{"__leaf__":"Vp5"}
```

Parsing this:

1. Nodes `Vp1..Vp5` form a single chain (`Vp1 → Vp2 → Vp3 → Vp4 → Vp5`).
2. The `{"__leaf__":"Vp5"}` line sets the current leaf to `Vp5` (here also the
   last node).
3. Walking parents from `Vp5` and reversing yields the transcript order
   `Vp1, Vp2, Vp3, Vp4, Vp5`.
4. `Vp3`'s tool call (`call_abc`) pairs with `Vp4`'s result (same `call_id`).
5. `Vp5` is turn-final and carries the `provider_resume` token.

Rendered transcript:

- *(system)* You are a helpful coding agent.
- **User** (claude-opus-4-8): What files are in the repo root?
- **Assistant**: "Let me list the directory." → calls `list_dir({"path":"."})`
- **Tool `list_dir`** → `["README.md","pyproject.toml","src"]`
- **Assistant**: The root contains README.md, pyproject.toml, and src/.

---

## 11. Quick reference

| Concept            | Where                                                                 |
|--------------------|-----------------------------------------------------------------------|
| Session file       | `~/.stratacode/workdirs/<encoded-workdir>/sessions/<id>.jsonl`        |
| Session id         | `<YYYYMMDD-HHMMSS>_<nanoid8>` (the filename stem)                      |
| Record format      | JSONL; node lines + `{"__leaf__": id}` control lines                  |
| Node fields        | `id`, `parent_id`, `ts`, `kind`, `entry`, optional `meta`             |
| Kinds              | `system_instruction`, `user_message`, `model_response`, `tool_result`, `summarization` |
| Tree linkage       | `parent_id` → parent `id`; root has `parent_id == null`              |
| Active tip         | last valid `__leaf__`, else last node line                           |
| Transcript         | parent-walk leaf → root, then reverse                                |
| Tool call ↔ result | `call_id` match, else `name` + document order                        |
| Catalogue cache    | `sessions/index.json` (rebuildable; not authoritative)               |
