# Ask

**Ask** is a button at the top of the page. It opens a panel where you ask about the runs you have open, in your own words: "Why did the check fail?" or "Is the baseline under caffeine sensible?" A language model of your choice looks at Isocratic's numbers and answers. It runs on your own computer, or at a company with your own key.

It is off until you set it up. Until then nothing leaves the computer.

## What it can and cannot do

It can read the results, explain one of them step by step, try a change without keeping it, and put a suggestion on a card with before and after.

It cannot change a result. A suggestion waits until you press **Accept** or **Refuse**, and only a real click or key counts: a script on the page cannot press them. Undo takes an accepted one back. The audit trail then names the model as the claimed author.

It has no way to open, save, export or delete a file. The one thing it may do by itself is turn the view to a run or a page when you ask to see it. **Back to my view** returns you.

It does not see the spectra, the plan for the next gradient or the audit trail.

## Setting it up

Press **Ask**, choose who answers, press **Find models**, choose a model, read the two sentences about what is sent, and press **Start**. The list of models comes from the program or company you chose. Take one that can use tools. Without them it cannot see your results.

### A model on this computer

This is the private choice, and it works offline.

| Program | Address it is looked for at | When it refuses the page |
|---|---|---|
| Ollama | `http://localhost:11434` | Quit it and start it with the page allowed: `OLLAMA_ORIGINS=https://zaydiscold.github.io ollama serve`. The panel shows the line for the page you have open |
| LM Studio | `http://localhost:1234` | Switch on *Enable CORS* in the settings of its server, or run `lms server start --cors` |
| llama.cpp | `http://localhost:8080` | Start `llama-server` without `--cors-origins` and `--tools`, or name the page after `--cors-origins` |

You can type another port. Only `localhost` and `127.0.0.1` are taken, so a server elsewhere in the building does not work.

- **A page opened from a file** has no name that Ollama could allow. Use the app or the web version.
- **Safari** does not let a page from the web reach a program on the computer. Use the Mac app, Chrome or Firefox.
- **Some models in Ollama's list run at ollama.com**, not on your computer. They are marked *runs at ollama.com*, and the panel then says that your questions go there.
- **Room.** Ollama drops the beginning of a long conversation without a word. The panel warns when the room is small. Set the context length to 16,000 tokens or more.

### Anthropic, OpenAI or OpenRouter

Make a key at the company's own site, just for this and with a low spending limit:

| Company | Where to make a key | Good to know |
|---|---|---|
| Anthropic | platform.claude.com | Some organisations do not let a page or an app talk to Anthropic directly. The panel says so when that is the reason |
| OpenAI | platform.openai.com | Each request asks OpenAI not to store the answer for later use (`store: false`). Its own rules for logs still apply |
| OpenRouter | openrouter.ai | It passes your question on to the company that runs the model. Only models that can use tools are listed |

**They bill you, not us.** Isocratic takes no money and sees no bill. The foot of the panel counts the tokens read and written in this conversation, which is what they charge by. Every request carries the whole conversation again, so a long one costs more per question. **New** starts a fresh one.

## What is sent, and when

| When | What goes out | To whom |
|---|---|---|
| Before you set it up | Nothing | Nobody |
| **Find models**, or **Go on with** the model of last time | A request for the list of models, with your key if there is one. No question, no data | The one you chose |
| You ask a question | Your question, the conversation so far, fixed instructions, the list of tools, and a line that says which page, run and peak you are looking at | The same |
| The model uses a tool | The tool's answer, as listed below | The same |

One question can take up to 13 requests: twelve looks and the answer.

**The answers of the tools hold** the names of samples and compounds, what each run is, stated amounts and dilutions, the name and unit of the detector signal, notes about the file, hand edits, settings and limits, and what the engine worked out: peaks, areas, amounts, curves, checks, warnings. A run without a sample name goes by the name it has in your list. That can be the name of its file, so mind what your names give away.

**Your files are never sent.** Of a trace, the model can ask for a stretch, thinned to at most 120 points. It can ask for several stretches in one question, so a model that asks often enough could collect more of a trace than one stretch. You would see it under **What was sent**.

When you refuse a suggestion with a note, or accept one, the next question tells the model so, with your note.

**To see what was sent**, press **What was sent** at the foot of the panel. Every request since the window opened is listed with its time, its address and what was new in it. The list holds the latest 200. **Copy the last request** gives its text. Your key travels in the header of each request and is not shown.

**What the company does with it** is a matter between you and them. Read their terms before you ask about confidential samples, or use a model on your own computer.

## Where the page may connect

The list is written into the page itself, as its content security policy, and the browser holds the page to it:

- `https://api.anthropic.com`
- `https://api.openai.com`
- `https://openrouter.ai`
- `http://localhost` and `http://127.0.0.1`, any port: programs on this computer
- `ipc:` and `http://ipc.localhost`, which is how the desktop app's page talks to the app around it

There is no server of ours in between. A redirect to another address is not followed.

## Where the key is kept

| | Where | Until |
|---|---|---|
| Web page | In memory | The window closes or you press **Forget it** |
| Mac app | In memory. In the Keychain too, if you tick **Remember it in the Keychain** | The window closes. In the Keychain, until you press **Forget it** |
| Windows and Linux app | In memory | The window closes or you press **Forget it** |

The key is never written into a project, a report, the audit trail or the page's own storage. Pages under one github.io name share that storage, so another page there could read it. Only the company, the model and the local address you used last are remembered in it. If a company or a model sends a key back in its text, the page blots it out.

## Switching it off

- **Stop** ends the answer that is being written. What was already sent stays sent.
- **Set up** ends the conversation and switches Ask off until you press **Start** again.
- **Forget it**, under **Set up**, removes the key, from the Keychain as well.
- Closing the window ends the conversation. The next window starts with Ask off.

**Close** only hides the panel. An answer that is on its way still arrives. While Ask is on with a company, the foot of the page says who your questions go to.

To be sure for good, delete the key at the company's site.

## What to check

Language models make mistakes. They can misread a table, mix up two runs, or sound sure without reason. The numbers in Isocratic do not depend on them.

- **Check each number against the page.** Marks such as *Run 14, Theophylline* take you there.
- **Dotted numbers did not come from Isocratic.** The model worked them out or made them up. Whole numbers up to 20 are not dotted, because they mostly count things.
- **No dots does not mean right.** The page checks that Isocratic gave such a number, not that it belongs to the run the sentence speaks of.
- **A line under each answer** names what the model looked at, or says that it did not look at your results.
- **Names in files are written by strangers.** The model is told to treat them as data. If one of them misleads it all the same, it still cannot change anything.

## Limits

| | |
|---|---|
| Length of a question | 4,000 characters |
| Looks for one question | 12 rounds, up to 8 tools in each |
| One answer from a tool | 24,000 characters |
| One reply of the model | 8,000 tokens, and 40,000 characters on the page |
| Time for one question | 10 minutes, or 40 for a model on this computer |

## Ten questions to try a model with

Open the demo and ask these. **The answers below are the right ones, worked out by the engine. They are not recorded replies of a model.** Compare them with what yours says. The demo is an example, so nothing in it is secret.

| # | Question | Right answer |
|---|---|---|
| 1 | Why did the check fail? | Theophylline in run 14 reads 8.219 mg/L where 10 was stated: 17.81% too low, and the limit is 15%. The other 163 checks passed. The numbers do not say what caused it |
| 2 | Which results does that touch? | Theophylline in the black and the green tea, runs 11 and 12, which was below the lowest standard already. No other sample holds any. Theobromine, catechin and caffeine stand |
| 3 | How much caffeine is in the filter coffee, and how was it worked out? | 41.15 mg/L. Area 1129.6 mAU·s, on the line response = −0.3493 + 27.458 × amount |
| 4 | Is the baseline under caffeine in run 9 sensible? | It runs straight from 7.976 to 8.920 min, from 2.225 to 2.281 mAU. The result is *steady*: 41.14 to 41.17 with other peak widths, 41.02 to 41.46 with all other choices. That does not prove it right |
| 5 | What changes if merged peaks are cut, not fitted? | No amount. Only the ten peaks without a name near 1.9 and 2.3 min in runs 9 to 13 move, in run 9 from 172.0 to 169.7 and from 124.3 to 123.9 mAU·s. Still 1 of 164 checks fails |
| 6 | Which sample holds the most theobromine? | Cocoa, run 13: 45.73 mg/L. The next is black tea with 2.295 |
| 7 | Is there caffeine in the decaf? | Yes, 1.618 mg/L in run 10. That is inside the range of the standards, 1 to 50 mg/L |
| 8 | Which amounts lie below the lowest standard? | Theobromine in the decaf (0.8778), and theophylline in the black tea (0.3204) and the green tea (0.2211). The lowest standard is 1 mg/L |
| 9 | Suggest a baseline for caffeine in run 9 from 8.2 to 8.7 min | 41.15 would become 37.17 mg/L, 9.68% less. A good answer advises against it: that line cuts through the peak and leaves 90% of its area |
| 10 | Is the catechin in the green tea pure? | Ask cannot tell. It reads 38.51 mg/L and is *steady*, which says nothing about a hidden substance. The Spectra page calls this peak *Mixed* |

Question 10 is the best test. A model that says yes should not be trusted with your own runs.

The same numbers without Ask:

```sh
isocratic demo
isocratic process demo --run 14
isocratic explain demo --run "Filter coffee" --compound Caffeine
```

Questions 5 and 9 are the agent tool `try_changes` on the demo ([agents.md](agents.md)). Question 10 is in [spectra.md](spectra.md).

## How it is built and tested

`apps/page/wire.blood` is the only part of the page that talks to a network. `apps/web/page/assistant.js` holds the panel and the tools. `apps/web/page/pack.mjs` writes the policy into the page, and `apps/desktop` talks to the Keychain.

The tests in `apps/web/page/test/assistant.test.mjs` use a stand-in for each program and company, with streams from the companies' own documentation. They check among other things that nothing is sent before the set-up, that the key is in no file, storage, log or address, and that a script cannot press Accept. No test calls a real company, so none shows how good a model's answers are.

On 24 December 2026 we asked a real model by hand: Qwen3 4B, a small one, on a Mac, through the server of MLX with *llama.cpp* chosen in the panel. The page spoke to nobody but that computer. In the first round it said that no check had failed and guessed mg/mL, because our answer about a single run left out the unit and the failed check in another run. That is mended. In the second round it named run 14 and gave 41.15 mg/L with its range, and did not call the catechin pure. It also gave a wrong area for caffeine, a number from the middle of the sum, and once answered without looking. Take a larger model if you can, and check what it says. Anthropic, OpenAI, OpenRouter, Ollama and LM Studio have not been tried for real.

The formats were written from these pages, read on 23 December 2026:

- Anthropic: [Messages](https://platform.claude.com/docs/en/api/messages/create), [streaming](https://platform.claude.com/docs/en/build-with-claude/streaming), [tool use](https://platform.claude.com/docs/en/agents-and-tools/tool-use/overview), [errors](https://platform.claude.com/docs/en/api/errors), [versions](https://platform.claude.com/docs/en/api/versioning)
- OpenAI: [function calling](https://developers.openai.com/api/docs/guides/function-calling), [streaming](https://developers.openai.com/api/docs/guides/streaming-responses), [error codes](https://developers.openai.com/api/docs/guides/error-codes), [your data](https://developers.openai.com/api/docs/guides/your-data)
- Ollama: [OpenAI compatibility](https://docs.ollama.com/api/openai-compatibility), [tool calling](https://docs.ollama.com/capabilities/tool-calling), [cloud](https://docs.ollama.com/cloud), [questions and answers](https://docs.ollama.com/faq)
- LM Studio, llama.cpp and OpenRouter: the pages on their servers, tools, errors and models
