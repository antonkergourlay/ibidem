---
title: AI search
description: AI search uses an optional 149 MB local model to find messages about a topic without the exact words, in French and English. See examples and limits.
section: search
order: 9
updated: 2026-12-07
published: 2026-12-03
related:
  - search/search-basics
  - reading/similar-messages
  - about/privacy
  - settings/reference
  - mcp/tools
  - about/command-line
  - command-line/settings-and-ai-model
screenshots:
  - file: ai-search-dialog.png
    alt: >-
      The dialog "Enable AI search with a local model?" over the message list, with a drawing that
      links the query March invoice to three messages, three examples of queries, the download
      size of 149 MB, a note about the MCP server and the buttons Never, Not now and Install
    caption: >-
      The dialog offers the model once your first mailbox is ready. It shows examples of what AI
      search finds and the size of the download.
faq:
  - q: Do I need the model to use Mbox Viewer?
    a: >-
      No. Every feature works without it, and search by keywords stays exactly the same. The model
      only adds AI search and better similar messages.
  - q: How large is the download?
    a: >-
      The download is 149 MB, made of two files. The app also stores about 28 MB of prepared data
      per 100,000 messages, inside the index folder of each mailbox.
  - q: Does AI search send my mail to the Internet?
    a: >-
      No. The model runs on your computer, and your messages never leave it. The download of the
      model sends nothing about your mail, and [Privacy and offline use](/docs/about/privacy)
      lists every connection the app can make.
  - q: Where does the model come from?
    a: >-
      It comes from Hugging Face. The model is potion-multilingual-128M by The Minish Lab, published
      under the MIT licence, and the app downloads an int8 copy of it that is 4 times smaller. The
      app checks each file against a SHA-256 checksum built into it before it installs anything.
  - q: Can I search in French and find English messages?
    a: >-
      Yes. The model places French and English text about the same topic close together, so a query
      in one language finds messages in the other. The model covers about 100 languages, and the app is
      tested with French and English.
  - q: Why does a result carry the badge By meaning?
    a: >-
      The badge marks a message that contains none of your words in the way keyword search needs.
      The app found it because its topic is close to your query.
  - q: Do operators such as from or after still work with AI search on?
    a: >-
      Yes. Operators, negations and words under an operator keep filtering the results. Only the
      plain words of the query are compared by meaning.
  - q: How do I remove the model?
    a: >-
      Open **Settings**, go to the **AI search** tab and click **Remove the model…**. The app deletes
      the model and the prepared data of every mailbox, and the **AI search** button offers the
      installation again. The startup dialog no longer offers the model.
  - q: Why did the app not find a message that I know is there?
    a: >-
      The model compares topics and can miss a paraphrase that shares no concept with your query.
      Turn **AI search** off and search for a word that the message contains, or add a synonym.
  - q: Can I stop the startup dialog from coming back?
    a: >-
      Yes. Click **Never** in the dialog, or untick **Suggest the installation at startup** in
      Settings. **Not now** hides the dialog for 7 days. After you remove the model, the dialog
      no longer comes back until you tick the checkbox again.
  - q: Can an AI agent search by meaning?
    a: >-
      Yes, once you installed the model in the app. The MCP tools `search_messages` and
      `search_all_mailboxes` accept `mode`, and the server never downloads anything itself.
  - q: Can you give an example?
    a: >-
      Yes. With **AI search** on, the query `March invoice` also finds a message titled "Facture de
      mars" and another titled "Your payment of 03/2026", although neither contains the words you
      typed. The [Examples](#examples) section lists four more.
  - q: Can I install the model from a terminal?
    a: >-
      Yes. Close the app, then run `mbox-viewer --install-model`. The option `--allow-fallback`
      accepts the larger download from the fallback server in advance, `--model-status` shows
      whether the model is installed, and `--uninstall-model --yes` removes it. [Settings and the AI
      model from a terminal](/docs/command-line/settings-and-ai-model) gives the details.
---

AI search finds the messages that talk about a topic, even when they do not contain the words you
type: it searches by meaning, in French and in English. A search for `flight cancelled` can find
"Your trip to Lisbon will not take place", and a French query such as `facture impayée` can find
an English reminder about an unpaid invoice. It needs a small language model that you download
once, on request, and that runs on your computer. In Mbox Viewer {{version}} the model is
optional, so the app works exactly as before until you install it.

## What does AI search add?

Keyword search finds the messages that contain your words. AI search turns each message and
each query into a list of numbers that describes its topic, then finds the messages whose topic is
closest to the query. It adds three things to the app.

- The **AI search** button of the search bar finds messages about the same topic as your query, in
  French or in English.
- The **Similar messages** section of the reading pane finds messages with the same topic as the
  one you read, even when they use other words.
- An AI agent and the command line can ask for the same kind of search with a `mode` setting.

The model is potion-multilingual-128M by The Minish Lab. It covers about 100 languages and is
published under the MIT licence. Its vocabulary comes from BAAI/bge-m3, which is also published under the MIT licence.

## Examples

Each line below shows a query typed with **AI search** on, then subjects of messages that it also
finds. None of these subjects contains the words of the query, and some of them are in the other
language.

- `March invoice` finds "Facture de mars", "Invoice for March services" and "Your payment of
  03/2026".
- `wifi connection problem` finds "Le routeur ne répond plus", "Can't connect to the network" and
  "Box en panne depuis hier".
- `dentist appointment` finds "Rappel : consultation du 12 mai" and "Dental appointment
  confirmation".
- `hotel booking in Lisbon` finds "Your booking confirmation, Lisbon" and "Confirmation de séjour".
- `late refund` finds "Refund status" and "Votre avoir sera crédité sous 10 jours".

Exact words still come first: an order number or an address is found as before. The startup
dialog shows the first three examples under the heading "You type / it also finds".

## What it does not do

AI search compares the topic of your query with the topic of each message. It does not read the
query the way a person would, so some queries work better as keywords.

- It does not understand negation. A query such as `messages without an invoice` finds messages
  about invoices, because the word "without" barely changes the topic. Use an operator with a minus
  sign instead: `-invoice` leaves out the messages that contain the word.
- It does not look up exact identifiers. An order number such as `A-48213` or an email address
  carries little meaning, so keyword search is the right tool for it. With **AI search** on, the
  hybrid ranking keeps the exact matches first.
- It ignores word order. "Olivia paid Noah" and "Noah paid Olivia" look the same to the model.
- It does little with a short query of one common word, such as `meeting` or `update`. Describe the
  topic in a few words instead. For instance, type `budget meeting moved to Friday`.

## Two ways to use AI

Mbox Viewer offers two separate ways to use AI with your mail. They differ in where your mail goes.

| | AI search | MCP server |
|---|---|---|
| What it does | It finds messages about a topic when you search in the app. | It lets an external AI agent search and read the mailboxes that you choose. |
| Where it runs | A local model runs on this computer and works offline after its download. | The agent runs in Claude Desktop, Claude Code or another MCP client. |
| Where your mail goes | Your mail stays on this computer. | What the agent reads is sent to its model provider (Anthropic for Claude, or another). |
| How to turn it on | Install the model, then click **AI search** in the search bar. | Enable the MCP server in **Settings**. |

The dialog that offers the model presents the second option in these words.

> To let an external AI agent read your mail instead (Claude Desktop, Claude Code or another MCP
> client), enable the MCP server in Settings. What that agent reads is sent to its model provider
> (Anthropic for Claude, or another), unlike AI search, which stays on this computer.

In the dialog, **Settings** is a button. It closes the dialog and opens the Settings on the MCP
server section. The [MCP server overview](/docs/mcp/overview) explains how to connect an agent and
which mailboxes it can read.

## How do I install the model?

Mbox Viewer offers the model in a dialog once per start, when at least one mailbox is open. On
your first use, the dialog appears as soon as your first mailbox is ready. The dialog reads as
follows.

> **Enable AI search with a local model?**
>
> Mbox Viewer can then find messages about a topic even when they do not contain the words you
> type, in French and in English, and suggest better similar messages.
>
> **You type / it also finds**
>
> - `March invoice` finds "Facture de mars", "Invoice for March services" and "Your payment of
>   03/2026".
> - `wifi connection problem` finds "Le routeur ne répond plus", "Can't connect to the network"
>   and "Box en panne depuis hier".
> - `dentist appointment` finds "Rappel : consultation du 12 mai" and "Dental appointment
>   confirmation".
>
> Exact words still come first: an order number or an address is found as before.
>
> This needs a one-time download of 149 MB. The model is stored in the app data folder on this
> computer, and you can remove it at any time in Settings.
>
> After this download, the model works offline, and AI search sends nothing over the Internet.
>
> To let an external AI agent read your mail instead (Claude Desktop, Claude Code or another MCP
> client), enable the MCP server in Settings. What that agent reads is sent to its model provider
> (Anthropic for Claude, or another), unlike AI search, which stays on this computer.

Above the examples, a small drawing links the query `March invoice` to the three messages that it
finds. The examples and the paragraph about the MCP server stay in the dialog while the download
runs.

<!-- screenshot: ai-search-dialog.png -->

The dialog has three buttons.

| Button | What it does |
|---|---|
| **Install** | The download starts, and the dialog shows its progress. You can close the dialog, and the download goes on in the background. |
| **Not now** | The dialog closes and comes back in 7 days. |
| **Never** | The dialog never comes back. You can still install the model from Settings. |

The **AI search** button of the search bar opens the same dialog at any time while the model is not
installed. Without the model, the button has a dashed outline, and its tooltip reads "AI search:
install the local model (149 MB, once)". During the download, a thin line under its label
shows the progress, and a click opens the dialog with the progress and **Cancel**.

You can also install the model at any time from Settings.

1. Click the gear button in the top bar to open **Settings**.
2. In the **AI search** tab, click **Install**.
3. Wait until the status reads "Installed". The section shows the progress of the download, and
   **Cancel** stops it.

A cancelled or interrupted download resumes where it stopped at the next **Install**. Once the
model is installed, the app prepares your mailboxes in the background. The next sections describe
this step.

## What is downloaded, and from where?

The app downloads two files from Hugging Face over HTTPS. Their addresses name a fixed revision,
and their sizes and SHA-256 checksums are built into the app.

| File | Source | Size |
|---|---|---|
| `model.safetensors` | `huggingface.co/soubruno/potion-multilingual-128M-int8`, an int8 copy of the official model | 130 MB |
| `tokenizer.json` | `huggingface.co/minishlab/potion-multilingual-128M`, the official repository | 18.6 MB |

The app follows redirects only to `huggingface.co` and to the Hugging Face download servers, whose
names end in `.hf.co`. It stops as soon as a file grows beyond its expected size. A file whose size
or checksum differs from the expected value is deleted, and nothing is installed. The files are
data only, so the app never runs anything that it downloads.

When the int8 copy is no longer available, the app offers to download the original model instead.
That download weighs 531 MB, and the app converts it on your computer into the same 149 MB model. It
starts this download only after you confirm the new size.

> Note: As with any download, Hugging Face sees the IP address of your computer and the names of
> the two files. The request carries no cookie, no account and nothing about your mail.

## Where are the model and the prepared data stored?

The model goes into the app data folder, where the indexes also live. The prepared data of each mailbox
goes into its index folder, in a file named `vectors.bin`.

| What | macOS | Windows | Linux |
|---|---|---|---|
| Model (149 MB) | `~/Library/Application Support/com.mboxviewer.viewer/models/` | `%LOCALAPPDATA%\com.mboxviewer.viewer\models\` | `~/.local/share/com.mboxviewer.viewer/models/` |
| Prepared data of a mailbox | `indexes/<mailbox id>/vectors.bin` in the same folder | `indexes\<mailbox id>\vectors.bin` in the same folder | `indexes/<mailbox id>/vectors.bin` in the same folder |

The prepared data takes about 28 MB per 100,000 messages, so a mailbox of 500,000 messages needs
about 140 MB. It is deleted with the index when you remove the mailbox from the list. The model
takes about 200 MB of memory while the app uses it, and the app unloads it after 5 minutes
without an AI search or a preparation.

[Where your data lives](/docs/getting-started/where-your-data-lives) lists the other files of the
app data folder.

## How does the app prepare a mailbox?

The app computes one vector per message. It reads the subject and the first 2,000 characters of
the body. It leaves out quoted lines and everything after a signature line. The text of attachments
is not used.

- A mailbox opened after the installation is prepared right after its indexing.
- A mailbox indexed before the installation is prepared in the background. The app prepares one
  mailbox at a time, and an AI search moves its mailbox to the front of the queue.
- An interrupted preparation continues at the next start.
- After a reindex, the app checks every message against its vector and prepares only the
  messages that changed. Until this check ends, AI search shows its coverage warning and the
  results come from keywords.

Preparation is fast: in the tests of the developers, a mailbox of 50,000 short messages took
about one second on an Apple M1 Pro. The **AI search** tab of Settings shows how many
mailboxes are prepared and the progress of the mailbox being prepared. You can search while
a mailbox is being prepared. A warning under the search bar then tells you how many messages AI
search already covers. For instance, it can read "AI search covers 12,000 of 50,000 messages for
now".

## How do I use AI search?

1. Select a mailbox and type your query in the **Search mail** bar.
2. Click the **AI search** button at the right of the bar. It stays on until you click it again.
3. Read the results. Messages that match your words come first, and messages found only by
   meaning carry the badge **By meaning**.

Without the model, a click on **AI search** opens the dialog that installs the model. Once the model
is installed, the button turns AI search on and off. When you turn it on, the list
switches to **Relevance** order, and you can still pick **Newest** or **Oldest**. The button
keeps its state until you close the app.

Write the topic in a few words, the way you would describe it to someone. The query works best with
nouns and verbs that name the subject, such as `contract renewal` or `retard de livraison`.
Operators keep filtering the results, so `from:olivia budget meeting` compares "budget meeting" by
meaning and keeps only the messages from Olivia.

| Part of the query | With **AI search** on |
|---|---|
| Plain words and quoted phrases | They are compared by meaning, and they also match as keywords. |
| `from:`, `label:`, `after:`, `has:attachment`, `tag:` and the other operators | They filter the results as usual. |
| A word with a minus sign, such as `-newsletter` | It excludes the messages that contain it. |
| A query with operators only | It runs as a keyword search, and a warning says so. |

## How does AI search rank the results?

With **AI search** on, the app runs two searches and merges their results.

1. The keyword search of the full query ranks the messages that contain your words.
2. The search by meaning ranks the messages that pass the filters of the query by how close their
   topic is to the plain words of the query. It keeps the 1,000 closest messages and drops the
   messages that are too far from the query.
3. The app merges the two lists by reciprocal rank fusion. Each message gets the sum of
   1 / (60 + its rank) over the lists that contain it, and the highest sum comes first. A tie puts
   the newest message first.

A message that ranks well in both lists comes first. Exact keyword matches therefore stay near the
top, and the messages found only by meaning follow them. The total in the header of the list
counts the messages of both lists.

The merge uses the 1,000 best keyword matches. When a query has more keyword matches, the others
follow the merged list by relevance, so every exact match stays in the results. A date sort orders
all of them by date.

## What changes for similar messages?

When the model is installed and the open message is prepared, the **Similar messages** section
merges two lists in the same way. One list holds the messages that share the most distinctive
words with the open message. The other holds the messages whose topic is closest to it. The
section still leaves out the message itself, its conversation and its copies with the same
Message-ID. Without the model, the section works on words only. The page
[Similar messages](/docs/reading/similar-messages) describes that method.

## Can an AI agent or the command line search by meaning?

Yes. Both use the model that you installed in the app, and neither downloads anything.

| Tool | Setting | Values |
|---|---|---|
| MCP tools `search_messages` and `search_all_mailboxes` | `mode` | `keyword` (the default), `semantic` or `hybrid` |
| Command line `--search` and `--search-all` | `--mode` | `keyword` (the default), `semantic` or `hybrid` |

The `hybrid` mode works like the **AI search** button. The `semantic` mode returns only the messages
found by meaning, ordered by closeness or by date. Without the model, `semantic` and `hybrid` fail
with the code `model_not_installed`. The [Tools reference](/docs/mcp/tools) and the
[Command line](/docs/about/command-line) page give the details.

## How do I remove or reinstall the model?

1. Open **Settings** and go to the **AI search** tab.
2. Click **Remove the model…** and confirm.

The app stops the preparations, deletes the `models` folder and deletes the `vectors.bin` file of
every mailbox. The **AI search** button offers the installation again, and search works on keywords
only. Your
mailboxes, indexes, tags and folders stay as they are.

**Download again** replaces the model files with a fresh copy and keeps the prepared data. Use it
when the status says that the model cannot be read.

## What are the other limits of AI search?

The model is small and fast, and it compares the general topic of short texts. These limits
follow from that design, in addition to the cases of [What it does not do](#what-it-does-not-do).

- It can miss a paraphrase that shares no concept with your query. In the tests of the
  developers, it ranked the expected message first for 10 queries out of 12.
- It reads the subject and the first 2,000 characters of the body. The text of attachments and
  the end of long messages are not compared.
- Rare proper nouns carry little meaning. Search for them as keywords.

Keyword search keeps every exact match in the results, which covers most of these cases. The
badge **By meaning** tells you which results come only from the model.

## What do the warnings and errors mean?

| Message | What happened | What to do |
|---|---|---|
| AI search covers 12,000 of 50,000 messages for now | The mailbox is still being prepared. | Wait for the preparation to finish. Keyword matches are complete. |
| AI search needs words to compare: the query was searched by keywords only | The query holds only operators. | Add a few words that describe the topic. |
| The AI search model is not installed | An agent or the command line asked for an AI search. | Install the model in Settings, or search by keywords. |
| The download of the AI search model failed | The network or the server stopped the download. | Check the connection and click **Install** again. The download resumes. |
| The downloaded file … is not the expected one, so nothing was installed | A file differs from its checksum. | Click **Install** again. If it fails again, report it. |
| There isn't enough disk space to install the AI search model | The disk of the app data folder has less free space than the download needs. | Free some space and click **Install** again. |
| The AI search model can't be read. Download it again in Settings. | A model file is missing or damaged. | Click **Download again** in Settings. |
