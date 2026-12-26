# Native MCP discovery

In Connections, choose **Add tools** to browse the marketplace or **Custom connection**
to supply your own endpoint or command. Add or edit a project or all-project connection
and enable **On-demand tools**. New tasks include enabled project connections automatically. Direct delivery
remains the default for existing connections. A task's selected connection IDs
carry into continuations; each attempt takes a fresh configuration snapshot.

Jackalope starts selected upstream connections lazily inside the native runtime.
Codex, Claude, OpenCode, Kimi and a custom ACP agent receive the authenticated
Jackalope MCP endpoint; Grok and Antigravity use the same search/execute operations
through the local HTTP harness. Other custom agents use their configured adapter.
Manual, queued and scheduled attempts use the same launch path. No model API proxy, additional API key, Node sidecar or embedding
model is required by the broker (an upstream stdio server may require its own runtime).

The task bridge supplies private, zero-TTL tool catalogs for both legacy MCP clients
and revision 2026-07-28. Static catalogs do not advertise change notifications.
The internal OpenCode deferred-catalog experiment negotiates legacy revisions because
its updates use in-stream notifications rather than `subscriptions/listen`.

## Marketplace and connection setup

The marketplace opens on a bundled Recommended collection. `curated-servers.ts`
contains publisher identity, source/setup links, authentication requirements and
connection presets. Keep these aligned with publisher documentation, pin local
package versions, and preserve isolated browser profiles. AllMCPs search is broader
discovery, not a source of trusted installation commands for curated entries;
matching directory IDs resolve to the bundled preset. Recommendations are editorial
choices, not security audits or live service-health claims.

Recommended browsing does not request the AllMCPs directory. All servers and search
use AllMCPs; opt-out hides both discovery views while preserving saved connections.
Source icons may load publisher avatars. Directory failures leave recommendations
and custom setup usable. Never load a detail endpoint for a made-up registry ID.

The form defaults to a remote URL and keeps identifiers, environment variables and
client JSON in Advanced settings. Bearer tokens use a masked field; unrelated
headers and client options survive token changes. Save and check stores the settings
before probing. A failed check offers editing and retry without losing the saved
connection. Local checks execute the configured process and may download packages.
Disabled connections are retained and omitted from new task attempts.

OAuth presets use direct Codex/Claude delivery and a separate sign-in step. Buttons
use the current project's selected agent account, including for all-project
connections. Other accounts require separate authorization. The native check cannot
verify CLI-owned OAuth. Platforms without the native sign-in launcher require the
agent's terminal flow. Saving does not establish authentication or tool execution.

Copied connection diagnostics redact credentials, environment values, arguments,
opaque options and URL paths/query values. They are for sharing structure, not
reinstallation. Tool lists and checks are observations; editing or deleting a
connection invalidates its check and discards late probe responses.

## Connected apps through Composio

Agents → Tools → Apps links the person's own Composio project. The project
key (`ak_…`) is validated by creating a Composio tool-router session for a stable
per-installation user, then stored with the session identifiers in the profile's
protected integration storage; the renderer only receives a key hint. The same key
for the same profile keeps its Composio user, so existing connections survive a new
session. A missing session is recreated for that user before a sign-in link.

Saving the key writes one global, managed, on-demand connection (`composio`) whose
HTTP header carries the key in Jackalope's protected configuration. Managed entries
are not copied into Codex, Claude or Grok client files. Removing the key deletes that
connection; accounts remain in the Composio project unless disconnected first.

Connect requests a Composio-hosted sign-in link and opens it in the person's browser.
Only HTTPS `composio.dev` links are opened or delivered. Jackalope never receives
third-party credentials; Composio owns their lifecycle. Disconnect deletes the account
with upstream revocation and is limited to accounts of this installation's user.
Apps without a Composio-managed sign-in need an auth config in that project. Usage is
billed by Composio to the person's project; Jackalope does not proxy or meter it.

## Discovery and execution

- `search_tools` / `POST /v1/tools/search`: keyword search over connection IDs,
  tool names and descriptions. All query terms must match. Empty queries browse;
  `server`, `offset` and `limit` support narrowing and pagination. Responses
  include complete matching schemas, opaque execution handles and the appropriate
  read/execute operation. No match does not mean the capability is absent; broaden the query or browse the connection.
- `read_tool` / `POST /v1/tools/read`: executes only definitions whose selected
  server declares `readOnlyHint: true` without `destructiveHint: true`. The
  declaration is a server contract, not a sandbox; only enable trusted connections.
- `execute_tool` / `POST /v1/tools/execute`: accepts a discovered `handle` and
  `arguments`. The upstream server validates arguments against its own schema.
  Jackalope checks that the full tool definition still matches discovery and
  preserves the upstream content, structured output and error flag. Completed results
  from older MCP revisions receive the discriminator required by the downstream
  [protocol](https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/schema/2026-07-28/schema.json); this does not repeat the upstream operation.
- The broker preserves configured `enabled_tools` and `disabled_tools` lists.
  Discovery is not permission to perform an action. Execution is deliberately
  absent from Claude's automatically allowed harness tools, so Claude's permission
  prompt (or, on a computer, the bridge) asks before it runs. Codex's current
  noninteractive approval policy also blocks writes that require confirmation; use
  direct delivery or explicitly configure the client's permissions for those tools.
  A denied CLI permission must not be bypassed using HTTP or another tool.

An agent on a project's computer receives only on-demand connections. Directly delivered
connections are withheld there. HTTP connections, and every connection of a read-only
attempt, stay with the broker on this device and reach the agent through the bridge
relay, so their credentials, OAuth and processes stay here; results are bounded to the
relay's answer limit, and Claude Code's `execute_tool` calls are approved at the bridge
because it runs without its permission prompt. A writing attempt's stdio connections run
on the computer instead, in the workspace the agent edits, as the agent's own MCP
servers: Jackalope resolves their command, arguments and environment (including
`${NAME}` project secrets available to computers) on this device and sends them with the
run like project secrets, and Claude Code asks the bridge before each of their tools
runs. One whose program cannot run there falls back to the broker only when it does not
use the workspace and is withheld otherwise; see [agents on a
computer](BOT-COMPUTERS.md#agents-on-a-computer).

Catalogs, handles, processes and connection credentials are isolated by attempt.
The selected agent account directory is applied to upstream stdio processes;
HTTP connections use their explicitly configured headers or bearer environment
variable. The broker does not read another agent's OAuth tokens. Server metadata
is untrusted and cannot add connections or expand task scope.

Remote HTTP and SSE endpoints require HTTPS. Plain HTTP is allowed only for
loopback hosts (`localhost`, `127.0.0.0/8` or `::1`). URLs cannot contain embedded
credentials or fragments; use the connection's authentication fields. Validation
also runs before native probes, authentication and task delivery. Existing saved
HTTP endpoints remain editable, but insecure remote endpoints must be changed to
HTTPS before use. Native requests do not follow redirects with credentials.

Discovery returns five tools by default (maximum eight), with a 64 KB schema
budget. At most 32 handles are retained; old handles require another search.
Catalogs are cached for 60 seconds, with explicit refresh. Every execution checks
the current tool definition. Calls are serialized within an attempt. There is
no automatic replay after disconnect, timeout or failure because the operation
may already have taken effect.

Limits: 16 selected discovery connections, 1,024 tools and 2 MB of definitions per
connection, 32 KB per definition, 64 catalog pages, 15-second upstream discovery,
45-second overall search, 60-second execution, 60 KB of arguments and 1 MB returned
result (about 480 KB for an agent on a computer, beyond which a preview is returned). Excessive
catalogs fail explicitly; use direct delivery when these limits are unsuitable.
Stopping/completing an attempt revokes access and terminates its owned MCP process
trees. The broker persists only usage counters, not credentials or its catalog.
Tool schemas/results may still appear in activity reported by the agent.

## Management and measurement

Calls may opt into `output: {jsonPointers: ["/structuredContent/items"], maxChars: 6000}`.
Pointers address the captured MCP response; missing pointers, errors and non-text
content preserve the original result. Small results also remain unchanged when
a preview would add overhead. A shorter response includes the selected data or a
clearly marked text preview and a `resultHandle`. `read_tool_result`, or authenticated
`POST /v1/tools/result`, accepts `{resultHandle, offset, limit}` to page through the
complete captured JSON without rerunning the upstream operation. Offsets count
Unicode characters. Follow `nextOffset` with the same handle.

Only the latest four selected results, each within the existing 1 MB capture limit,
remain in attempt-owned memory. Handles expire at attempt completion and cannot
cross attempts. These controls do not intercept tools delivered directly to a CLI,
grant permissions or filter failures. Usage records captured/returned response bytes
and snapshot reads, including expansion overhead; bytes do not establish token or
cost savings. Selection is deterministic and makes no model call.

Jackalope-owned global/project `mcp_servers.json` files use the same native protected
storage as device keys: Windows DPAPI, macOS Keychain or Linux Secret Service.
Valid legacy plaintext objects and existing Jackalope backup files migrate on read
or save; invalid files are preserved with an error. There is no plaintext fallback
when secure storage is unavailable. The configuration limit is 1 MiB. Save/rollback
preserves the protected format and selected tools still receive their credentials.
Third-party CLI configuration and delivery formats remain provider-owned and may
contain plaintext credentials; use environment references where the client supports
them. Configuration parse errors omit source snippets that could contain keys.


Configured-connection search also matches the last checked tool names and
descriptions. Expand a connection's tool list to inspect matches. A successful
check describes that observation, not persistent connection health.

Task details include discovery searches, upstream calls, failures, catalog size
and cumulative schema bytes returned. These are observed broker counters, not
billed tokens, total context size or proven savings. Small catalogs may cost more
with discovery; evaluate real tasks before enabling it broadly.

## Compatibility and follow-up

Use direct delivery for CLI-owned OAuth, legacy SSE, resources/prompts, sampling,
elicitation and other advanced client-specific fields. Unsupported configuration
fields fail explicitly instead of silently changing their behavior. Global and
per-agent configurations retain their existing delivery. Sharing OAuth across
agents/accounts is not implemented. Semantic ranking, batch execution, persistent
catalog caching and cross-project connection identity remain follow-up work.

Codex configuration overrides put server IDs inside a TOML table value. Its CLI
interprets the override key as a dotted path, so quoting a name inside that path
would become part of the server name. The table value preserves dotted IDs and
merges with existing configuration; see Codex's
[configuration documentation](https://learn.chatgpt.com/docs/config-file/config-advanced).
`cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib project_delivery_preserves_selection`
checks that a dotted ID survives inside the generated table value.

## Verification

The broker serializes execution within each connection while allowing independent
connections to proceed without holding a shared catalog lock across network waits.
Schema/allowlist checks, attempt cancellation and account ownership remain in force.
Usage records connection waits and tool execution separately.

Explicit field selections retain the complete original for `read_tool_result`
recovery in the attempt's latest-sixteen snapshot buffer. Missing required fields
preserve the original result. Unselected responses retain native delivery.

`JACKALOPE_RESULT_QUERIES=on` independently enables local queries over a captured
result through `read_tool_result.output`. It accepts the same row selection as the
initial read, without another upstream call. Row pages contain complete JSON rows
and a matching-row `nextOffset`; large individual rows require narrower columns or
a larger output budget. Truncated previews include bounded, partial array paths to
help form a query. Missing paths fail explicitly, and raw character reads still
recover the original. Attempt usage distinguishes selections, row queries,
fallbacks, truncation and snapshot queries so repeated expansion remains measurable.
Selected responses expose the same payload as text and `structuredContent` for
programmatic consumers. HTTP help describes row-query inputs, selected-row paths
and captured-result queries when the experiment is enabled.

With queries enabled, `JACKALOPE_RESULT_PREVIEW=on` also captures text/JSON
results larger than 16 KB when no output selection was requested, returning an
explicitly truncated 2,000-character preview and partial array paths. The full
original stays queryable through its handle; previews never establish all matching
records. Errors and non-text content remain intact, and explicit selections take
precedence. Both experiments are off by default and require end-to-end evaluation.
Lean HTTP tasks receive compact help with full browser, desktop, device and coordination
contracts available through `GET /v1/help?full=true`.

`JACKALOPE_INITIAL_TOOLS=small` can provide a complete small catalog and its handles
in launch context, avoiding a separate agent discovery call. It has a three-second
initialization budget and a four-tool, 6 KB limit. Partial, failed or larger catalogs
retain ordinary discovery. Metadata remains untrusted and each call still validates
the live schema and permissions. Include initialization and prompt bytes in comparisons.

Agents → Usage & quota → Routing includes an off-by-default Jev tool-discovery experiment.
In Jev mode it can promote strongly relevant tools for ambiguous searches using
the query, at most 4,000 task characters and 32 descriptions capped at 1,200
characters each. Exact tool names, empty-query browsing and nonempty local results
that fit the requested page stay local; reranking only helps when keyword search
misses or overflows that page. Schemas,
credentials and tool results are not included. The existing candidate scope and
execution permissions still apply; uncertain or failed evaluations retain local
ordering. Decision receipts record usage separately from agent execution, and
search responses include the receipt reference and elapsed decision time. Include
that overhead when comparing complete workflows. Downstream savings require live
task evidence; relevance scores alone do not establish correctness or savings.

The separate agent-questions option exposes `ask_jev` only for connected Jev scopes.
It accepts `{state, questions, sources?}`. Jev sees the task objective and acceptance
requirements as `task`, the supplied state as `input`, and native reads as `sources`.
For example:

```json
{
  "state": {"focus": "build failures"},
  "sources": {"report": {"kind": "file", "path": "report.md", "startLine": 1, "lines": 80}},
  "questions": {
    "dependency": {"type": "noul", "instructions": "Does `sources.report.text` describe a missing dependency?"}
  }
}
```

A source can instead use `{"kind":"tool_result","resultHandle":"...","jsonPointer":"/structuredContent/items"}`.
This reads the original captured response without reexecuting the upstream tool.
Expired handles, another attempt's handles, missing pointers and oversized evidence
fail explicitly. Batch independent questions sharing evidence; use a later request
only when it needs an earlier answer. Unknown or uncertain answers require inspection,
not automatic exclusion. See [usage and routing](USAGE-AND-ROUTING.md) for limits,
accounting and the opt-in policy.

Ordinary native tests cover stdio and authenticated HTTP discovery, pagination,
small schema responses, execution handles, changed definitions, allow/deny lists,
account-directory separation, protocol revision conversion and process cleanup. These are protocol fixtures.
Rendered browser checks cover connection/tool filtering, discovery editing, keyboard
focus and dismissal, light/dark appearance, reduced motion, 960×640 layout and the
task usage disclosure. Browser checks do not establish native or installed-app acceptance.

With the desktop Vite server running, execute
`node apps/desktop/scripts/verify-mcp-marketplace.mjs`. Set `JACKALOPE_PREVIEW_URL`
to its origin (default `http://127.0.0.1:5197`). The isolated browser fixture checks
curated discovery, token editing, OAuth handoff, saved-check recovery, duplicate
prevention, redacted copying and marketplace opt-out without using live accounts.

The opt-in `installed_agents_use_native_discovery` trial launches real installed
agents through TaskRuntime and Coordinator against a local echo fixture. Set
`JACKALOPE_MCP_TRIAL_REPO` to an absolute disposable Git checkout and
`JACKALOPE_MCP_TRIAL_PROFILE` to a new absolute profile directory. Optional
`JACKALOPE_MCP_TRIAL_AGENTS` is a comma-separated adapter list (default `codex,grok`).
The trial uses existing CLI sign-ins, makes model requests, retains local attempt
history, and removes only its temporary project connection. It does not establish
third-party OAuth, multiple live account or installed-app acceptance.
