---
name: security-review
description: Use when asked for a security review, or before merging a change that handles untrusted input, authentication, authorization, secrets, file paths, shell commands, database queries, deserialization, uploads, redirects or outgoing requests, to review the diff for vulnerabilities and report each with evidence.
---

# Security review

Review the diff, and the code it reaches, for ways an attacker's input ends up somewhere that matters. Report only what you can trace.

## 1. Scope

1. Get the change: `git diff <base>...HEAD` plus untracked files. Read each changed file in full, not only the hunks.
2. Mark every place data enters from outside the trust boundary: request parameters, headers, cookies, bodies, uploaded files, URLs, webhooks, messages, environment and configuration a user controls, file contents, model output, anything read back from storage that a user wrote.
3. Mark every sink in or reachable from the change: queries, shell commands, file paths, templates and HTML, redirects, outgoing requests, deserializers, dynamic code, logs, responses.

## 2. Trace each input to each sink

For every pair, follow the value through the code and note what validates, encodes or limits it on the way. Check these classes:

- **Injection.** SQL or NoSQL built by joining strings; shell commands built from input (prefer an argument list and no shell); template, header, log and LDAP injection; HTML output without the framework's escaping; `eval` and dynamic imports.
- **Secrets.** Keys, tokens or passwords in code, fixtures, comments, logs, error messages, URLs or client bundles; secrets compared without constant time; weak or home-made cryptography; predictable tokens.
- **Authentication and authorization.** A new route or handler without the check its neighbours have; a check on the client only; an object fetched by ID without confirming the caller may see it; role checks that trust a field the caller sends; missing CSRF protection on a state-changing request.
- **Deserialization and parsing.** Formats that construct objects or run code (pickle, YAML with unsafe loaders, native serialization, XML with external entities); prototype pollution through merged objects; unbounded sizes and depths.
- **Files and paths.** Path traversal through joined input; archive extraction that follows `..` or links; uploads stored with the sender's name or type; world-readable temporary files.
- **Requests and redirects.** A server fetching a URL the user supplies (internal addresses, metadata services, redirects to them); open redirects; permissive cross-origin rules; disabled certificate checks.
- **Data exposure.** Responses and logs that include more fields than the caller needs; errors that leak internals; personal data sent to a third party.
- **Resource limits.** Missing rate limits on sign-in and expensive routes; unbounded loops, allocations and regular expressions driven by input.
- **Dependencies and build.** New packages (who publishes them, do they run install scripts), unpinned versions, CI steps that run untrusted code with secrets.

Also check what the change removed: a deleted validation or check is a finding.

## 3. Confirm before reporting

For each candidate, write the path: where the input enters, each step it passes through, and the sink it reaches, with file and line. Then try to disprove it: an existing check upstream, a framework default, a type that cannot hold the payload. Keep only what survives. Where it is safe and local, confirm with a test or a harmless input; never against a system you do not own.

## Do not

- Do not report a pattern you could not trace from input to sink. Put it under "Worth a look" at most.
- Do not print a secret you find. Give the file and line, say what kind it is, and say it needs rotating.
- Do not run exploits against live or shared systems, and do not send project code or data to an outside service to check it.
- Do not fix findings in the same pass unless asked. Report first; fixes are a separate, reviewed change.
- Do not pad the report with general advice or findings in code the change does not touch or reach.

## Report

List findings by severity (critical, high, medium, low). For each: a one-line title, the file and line, the path from input to sink, what an attacker gains, and the smallest fix. Then list what you checked and found sound, and what you could not review (generated code, a dependency's internals, deployed configuration). If you found nothing, say that, and say what the review covered.
