---
title: "Local AI Coding Agents You Can Verify Offline"
description: "Set up local AI coding agents with OpenCode and Ollama, check hardware fit, and verify that file edits and tests work without cloud inference."
author: "caden-sumner"
date: 2026-12-10
slug: "local-ai-coding-agents"
tags: ["local AI coding agents", "local inference", "OpenCode", "Ollama"]
image: "https://app.lopebase.com/api/content/images/ba2d5dda-4e46-4bbb-877e-6567e902f103/cover-887bf6c759e1935a.png"
image_alt: "Local AI Coding Agents You Can Verify Offline"
image_kind: "title_card"
faq: [{"q":"Does a terminal coding agent count as local AI?","a":"Only the interface is necessarily local. Check the model provider and endpoint to establish where inference runs. The OpenCode and Ollama integration supports both local and cloud models, so either configuration can appear in a terminal."},{"q":"Can local AI coding agents work without internet access?","a":"Test that requirement after downloading the agent, model, and dependencies. The offline exercise above checks file reading, editing, and testing without package downloads or external services. A repository task that needs a remote service has an additional dependency to address."},{"q":"How much RAM or VRAM do I need?","a":"There isn't a useful single requirement for every configuration. Check the selected model's catalog entry and supported hardware, then observe memory placement with ollama ps. Test with your normal development processes open before deciding the machine has enough capacity."},{"q":"Does disabling Ollama cloud make the whole agent private?","a":"No. That setting controls Ollama's cloud features. It doesn't establish the behavior of the entire agent, its extensions, or the commands it runs. Use the offline exercise to verify a specific workflow, and avoid treating a local model as a blanket privacy guarantee."}]
---

A coding agent running in your terminal can still send every model request to a remote server. If you want local AI coding agents, verify where inference happens before you give one your repository.

Start with OpenCode connected to Ollama, then prove the setup can read a file, edit it, and run a test with external networking disconnected. The steps below give you that check without turning your real project into the experiment.

## Check What Actually Runs Locally

For this setup, OpenCode is the agent that reads files and runs commands. Ollama runs the selected model. Its [OpenCode integration documentation](https://docs.ollama.com/integrations/opencode) explicitly supports both local and cloud models, so installing Ollama alone doesn't establish that inference stays on your computer.

Use this checklist before your first repository task:

- Select a downloaded local model rather than a cloud model.
- Confirm that the model server is on your computer, rather than another machine or a hosted endpoint.
- Disable Ollama's cloud features if local-only operation is a requirement.
- Install the agent, model, language runtime, and test dependencies before disconnecting.
- Complete a fresh file-editing task with external networking disconnected.

Treat these as separate checks. A local interface establishes where you interact with the agent. A local model establishes where inference runs. An offline task tests whether that particular workflow needs an external service.

For a first trial, choose OpenCode and Ollama because they have a documented integration. The tradeoff is that you must supply the inference hardware and verify that your chosen model can perform the agent's file and command operations.

## Check Hardware Fit Before Downloading a Large Model

Start on the computer you already have. Check [Ollama's hardware support documentation](https://docs.ollama.com/gpu) for your operating system and GPU before assuming acceleration is available.

Don't use a model's download size as your entire memory budget. Ollama's [local FAQ](https://docs.ollama.com/faq) explains how models load into GPU and system memory and how to inspect their placement. Leave room for your editor, language server, test runner, and normal development processes.

For the example below, use `qwen3.5:9b` if it fits your machine. The [official model catalog](https://ollama.com/library/qwen3.5) lists that tag, tool support, and other sizes. This is a concrete setup example, not a claim that it is the best coding model.

Judge hardware fit during an actual editing task. Keep your editor open and run the test suite while the agent works. Record whether the machine stays responsive and whether the wait between an instruction and a useful action is acceptable to you.

Don't buy hardware based on a successful chat response. First establish that the complete agent loop works on a small task.

## Connect OpenCode to a Downloaded Model

Install Ollama from its [official download page](https://ollama.com/download), start it, and install OpenCode using the instructions in the integration documentation linked above. Complete installation while you're online.

Download the example model:

```sh
ollama pull qwen3.5:9b
```

Then create an empty directory for the trial and launch the agent there:

```sh
mkdir local-agent-trial
cd local-agent-trial
ollama launch opencode
```

Choose the downloaded local model in the launcher. Check the selected model before submitting your first task. Don't substitute a hosted model merely to get past setup, because that would test a different configuration.

In another terminal, inspect the downloaded and loaded models:

```sh
ollama list
ollama ps
```

The [Ollama CLI reference](https://docs.ollama.com/cli) documents these commands. `ollama list` shows available models; `ollama ps` shows models currently loaded. Run the latter while the agent is generating, since an idle model may no longer be loaded.

Record the exact model tag and your launch command. You'll need both when you repeat the offline check or move the setup to a real repository.

## Prove the Editing Loop Works Offline

Before disconnecting, disable Ollama's cloud features. In `~/.ollama/server.json`, add the following property, preserving any existing settings:

```json
{
  "disable_ollama_cloud": true
}
```

Restart Ollama afterward. Its local FAQ documents this setting and the expected log message, `Ollama cloud disabled: true`. This controls Ollama's cloud features. It doesn't disable networking for the agent or commands the agent executes.

Use a small Python task so the trial needs no third-party packages. Make sure Python is installed first. In your trial directory, create `normalize.py`:

```python
def normalize_name(value):
    return value.strip().lower()
```

Create `test_normalize.py` beside it:

```python
import unittest
from normalize import normalize_name

class NormalizeNameTests(unittest.TestCase):
    def test_trims_and_preserves_case(self):
        self.assertEqual(normalize_name("  Ada  "), "Ada")

    def test_rejects_blank_names(self):
        with self.assertRaises(ValueError):
            normalize_name("   ")
```

Run the baseline yourself:

```sh
python -m unittest -v
```

Use `python3` instead if that's how your installation exposes Python. Both tests should fail against the supplied implementation. Keep that output so you know you're testing a real change.

Disconnect external networking while keeping local loopback networking available. Start a fresh agent session in the trial directory and give it this prompt:

```text
Read normalize.py and test_normalize.py.
Run the existing tests, then fix normalize_name.

Requirements:
- Trim surrounding whitespace.
- Preserve capitalization.
- Raise ValueError for an empty or whitespace-only name.
- Change only normalize.py.
- Do not install packages or access the web.

Run the tests again and report the exact command and result.
```

Watch for actual file reads, an edit, and a test command. A response containing suggested code doesn't pass this check. Inspect `normalize.py`, then rerun the tests yourself before reconnecting.

A passing run establishes that this task completed without external connectivity. It doesn't establish that every future task will be offline or that the configuration makes no network attempts when connectivity returns.

## Move the Local Agent to One Real Task

Next, choose a repository task with existing dependencies and a check you can run locally. Prefer a bounded change such as handling one invalid input or correcting a small calculation. Avoid a first trial that requires downloading packages, contacting a staging service, or fetching documentation.

Give the agent the same concrete information you'd give a teammate. Name the behavior to change, the files it may edit, the files it must leave alone, and the exact existing test command. Put recurring repository guidance in your [project instruction file](https://jackalope.dev/blog/agents-md-claude-md-project-instructions/) rather than rewriting it for each task.

Separate waiting from correction work in your notes. Record how long you waited for useful actions, which instructions you had to repeat, and whether you had to repair the result. Those observations tell you whether local operation fits your daily work.

For a repeatable assessment on your own code, use the [bug-fix evaluation scorecard](https://jackalope.dev/blog/coding-agent-model-evaluation-bug-fix-scorecard/). Keep the inference location fixed during that trial so you don't accidentally evaluate a cloud-backed session.

Your next step is one accepted local change. Repeat the small offline check after changing the agent, provider configuration, or model, rather than relying on an earlier successful run.

## Keep Parallel Tasks Separate for Review

When you expand from one task to several, keep each task's changes and test evidence separate. [Jackalope](https://jackalope.dev/tour/) is a desktop workspace for running coding agents side by side on your projects. Each task gets its own Git worktree, and finished work comes back with its checks and evidence for review. You can sign up free.

Workspace organization and local inference are separate concerns. A desktop workspace doesn't establish where a model runs. Keep the provider checks and offline trial above as your acceptance test for local inference.

## FAQ

### Does a terminal coding agent count as local AI?

Only the interface is necessarily local. Check the model provider and endpoint to establish where inference runs. The OpenCode and Ollama integration supports both local and cloud models, so either configuration can appear in a terminal.

### Can local AI coding agents work without internet access?

Test that requirement after downloading the agent, model, and dependencies. The offline exercise above checks file reading, editing, and testing without package downloads or external services. A repository task that needs a remote service has an additional dependency to address.

### How much RAM or VRAM do I need?

There isn't a useful single requirement for every configuration. Check the selected model's catalog entry and supported hardware, then observe memory placement with `ollama ps`. Test with your normal development processes open before deciding the machine has enough capacity.

### Does disabling Ollama cloud make the whole agent private?

No. That setting controls Ollama's cloud features. It doesn't establish the behavior of the entire agent, its extensions, or the commands it runs. Use the offline exercise to verify a specific workflow, and avoid treating a local model as a blanket privacy guarantee.
