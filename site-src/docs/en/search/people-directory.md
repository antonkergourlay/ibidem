---
title: People directory
description: The People view lists everyone you exchanged mail with, with how many messages, when and in how many threads. A click on a person runs the matching search.
section: search
order: 8
updated: 2026-12-09
published: 2026-12-09
related:
  - search/statistics-and-filters
  - search/operators
  - reading/addresses-and-links
  - mcp/tools
  - command-line/reference
screenshots:
  - file: people-directory.png
    alt: >-
      The People view of Mbox Viewer lists the correspondents of the All mail mailbox, with their
      message counts, the first and last months of exchange, the conversations and the attachments.
      Olivia Bennett is selected, and her card on the right shows her counts and four search
      buttons.
    caption: >-
      The directory of a mailbox, sorted by number of messages, with one person selected and the
      searches that her card offers.
faq:
  - q: How do I open the people directory?
    a: >-
      Click **People** in the sidebar. It sits under the labels. The view lists the people of the mailbox
      that is open. **Back to messages** returns to the message list.
  - q: Who appears in the directory?
    a: >-
      Every address seen in the From, To or Cc field of a message of the mailbox, your own
      included. Each address is one person, with the name seen most often next to it.
  - q: What do the From and To columns count?
    a: >-
      From counts the messages the person sent. To counts the messages the person received in To
      or Cc. Messages counts every message where the address appears, so it can be lower than From
      plus To when someone is both the sender and a recipient.
  - q: How do I find one person quickly?
    a: >-
      Type a few words in **Filter people**. The list keeps the people whose name, address or
      domain contains every word, with case and accents ignored. Escape clears the filter.
  - q: How do I see all the messages of a person?
    a: >-
      Select the person, then click **All messages** in the card. The app runs the search, closes
      the directory and shows the results in the message list. **From them**, **To them** and
      **With attachments** run narrower searches.
  - q: How do I copy the address of a person?
    a: >-
      Hover the address in the card and click the copy icon that appears next to it. Every address
      of the app works this way.
  - q: Why does the directory take a moment to appear the first time?
    a: >-
      The first time, the app reads every message of the mailbox to count the exchanges, and a line
      shows its progress. The result is kept, so the next openings are immediate. It is rebuilt
      after the mailbox is indexed again.
  - q: Does the directory change my mailbox?
    a: >-
      No. It only reads the messages. It writes nothing to the `.mbox` file, the tags or the
      virtual folders.
  - q: Can an AI agent or a script read the directory?
    a: >-
      Yes. The MCP tool `list_people` and the `--people` command return the same list. They count,
      sort and filter the people in the same way as the view.
---

The People view lists everyone you exchanged mail with in a mailbox. For each person, it shows how
many messages you exchanged, how many they sent and received, the first and last months of
exchange, the number of conversations and the number of attachments. A click on a person opens a
card with the searches that find their messages. The directory needs Mbox Viewer 0.13.0 or later.

## How do I open the directory?

Click **People** in the sidebar. It sits under the labels. The number next to it is the number of people
in the mailbox that is open. The view replaces the message list, and **Back to messages** returns to
it.

The first time, the app reads every message of the mailbox to count the exchanges. A line shows
its progress, and the rest of the app stays usable meanwhile. The next openings are immediate, and
the directory is rebuilt after the mailbox is indexed again. A mailbox that is still being indexed
shows its people once indexing ends.

<!-- screenshot: people-directory.png -->

## What do the columns mean?

Each person is one address, seen in the From, To or Cc field of at least one message. The name
shown is the one seen most often with that address, and the card lists the other names under
**Also seen as**.

| Column | What it counts |
|---|---|
| **Messages** | The messages where the address appears in From, To or Cc |
| **From** | The messages the person sent |
| **To** | The messages the person received in To or Cc |
| **First** and **Last** | The months of the oldest and the most recent of these messages |
| **Threads** | The conversations these messages belong to |
| **Attachments** | The attachments of these messages |

A message someone sent to themselves counts once in **From**. Because a person can be both the
sender and a recipient of other messages, **Messages** can be lower than **From** plus **To**.

## How do I sort and filter the list?

Click a column header to sort by that column, and click it again to reverse the order. The list
starts with the people you exchanged the most messages with. Counts put the largest first, dates
put the most recent first, and names and addresses sort in alphabetical order.

Type a few words in **Filter people** to keep the people whose name, address or domain contains
every word. Case and accents are ignored, so `celine` finds Céline. The count at the top shows how
many people match. Escape clears the filter, and a second Escape closes the directory.

The Up and Down arrow keys move the selection in the list, and the card follows.

## How do I find the messages of a person?

Select a person to open their card on the right. The card repeats the counts with the exact dates
of the first and last messages, and offers four searches:

| Button | Query it runs |
|---|---|
| **All messages** | `{from:"<address>" to:"<address>" cc:"<address>"}` |
| **From them** | `from:"<address>"` |
| **To them** | `{to:"<address>" cc:"<address>"} -from:"<address>"` |
| **With attachments** | `{from:"<address>" to:"<address>" cc:"<address>"} has:attachment` |

The app runs the query in the search bar, adds it to the search history and returns to the message
list with the results. You can then refine the query like any other search, as the
[operators reference](/docs/search/operators) describes. A button is greyed out when it would find
nothing, for example **From them** for someone who never wrote to you.

To copy the address of a person, hover it in the card and click the copy icon that appears next
to it.

## Can an AI agent or a script read the directory?

Yes. The MCP tool `list_people` returns the same list and the same counts as the view. Its
`query` parameter filters the people like the **Filter people** field, and `sort` and `order` sort
them like the column headers. The `--people` command prints the same list in a terminal:

```sh
mbox-viewer --people "All mail" --query brightline --sort last
```

The [Tools reference](/docs/mcp/tools) lists every parameter of `list_people`, and the
[command reference](/docs/command-line/reference) describes `--people`.

## What is the directory good for?

- Find the people you wrote to most over the years, and when the exchanges started and stopped.
- Gather every message of one person, in both directions, with a single click.
- Type a domain such as `brightline.example` in the filter to list everyone from one company.
- Find the correspondents who sent the most attachments before you
  [search inside them](/docs/search/attachments-content).
