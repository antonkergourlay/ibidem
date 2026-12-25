---
title: Statistics and filters
description: The Filters panel counts the senders, months and labels of a search, and a click narrows it. AI agents get the same counts with get_statistics.
section: search
order: 7
updated: 2026-12-02
published: 2026-12-02
related:
  - search/search-basics
  - search/operators
  - search/labels
  - mcp/tools
  - about/command-line
screenshots:
  - file: filters-panel.png
    alt: >-
      The Filters panel of Mbox Viewer shows the top senders, a strip of monthly bars and the label
      counts of a search on the Projects/Atlas label. A chip that names this label sits above the
      seven results.
    caption: >-
      A click on the Projects/Atlas label in the panel added the filter and its chip, and every
      count now covers the seven matching messages.
faq:
  - q: How do I open the Filters panel?
    a: >-
      Click the **Filters** button in the header of the message list. The panel shows the top
      senders, the months and the labels of the current search. Click the button again to close it.
  - q: What does a click on a filter do?
    a: >-
      It adds the matching operator to your query, so the list keeps only the messages that also
      match that filter. A chip above the message list shows the added filter, and its cross removes
      it.
  - q: Do the counts follow my search?
    a: >-
      Yes. The counts cover the messages that match the current query. With an empty query, they
      cover the whole mailbox.
  - q: Which counts does the panel show?
    a: >-
      It shows the most frequent senders, the number of messages per month as a strip of small bars
      and the labels with their counts. The longest lists stop at the most frequent entries.
  - q: In which time zone are the months counted?
    a: >-
      The months and the weekdays are counted in the time zone of your computer, like the `after:`
      and `before:` filters. A click on a month therefore finds the messages that its bar counts.
  - q: Can I count messages by domain?
    a: >-
      Yes. Call the MCP tool `get_statistics` with `group_by` set to `domain`, or run
      `--stats <mailbox> "<query>" --group-by domain` on the command line. The domain is the part of
      the sender address after the @.
  - q: Do filters change my mailbox or my tags?
    a: >-
      No. Filters only read the index and change your query. They write nothing to the `.mbox` file,
      the tags or the virtual folders.
  - q: Why does a filter count differ from the number of results after a click?
    a: >-
      The two numbers match, because a sender click finds that exact address and a month click uses
      the same time zone as the count. When they differ, the index was rebuilt or the query changed
      in between, so run the search again to refresh the panel.
  - q: Can an AI agent read these statistics?
    a: >-
      Yes. `get_statistics` returns the same buckets as the panel for any query of a shared mailbox.
      It needs no extra permission, because it only reads.
---

The Filters panel shows who wrote the messages of a search, when they were sent and which labels
they carry. Each line gives a count, and a click on a line narrows the search to it. The same
counts are available to AI agents through the MCP tool `get_statistics` and to scripts through the
`--stats` command. The counts come from the index, so they appear at once on a large mailbox too.

## How do I open the Filters panel?

Click the **Filters** button in the header of the message list. The panel stays open while you
change the search, and its counts follow each new query. Click the button again to close it.

The panel has three parts:

- **Top senders** lists the most frequent sender addresses with their message counts.
- **Months** draws one small bar per month, and the height of each bar follows its message count.
- **Labels** lists the Gmail labels of the matching messages with their counts.

Every count covers the messages that match the query in the search bar. With an empty query, the
panel describes the whole mailbox.

## How do I narrow a search with a filter?

Click a sender, a month or a label. The app adds the matching operator to the query and runs the
search again. A sender adds `from:"<address>"`, which matches that exact address and not a longer
one such as `john.<address>`. A label adds `label:"<name>"`. A month adds
`after:` and `before:` around it, so March 2024 adds `after:2024/03/01 before:2024/04/01`. The new condition joins the
others with AND, so the result keeps only the messages that match both.

A chip above the message list shows each filter added this way, such as "From:
olivia@example.com", "Month: March 2024" or "Label: Projects". Click the cross of a chip to remove
that filter and widen the search again. You can stack several filters, for example one sender and
one month, and remove them in any order. When you remove a chip with the keyboard, the focus moves
to the next chip, so you can remove several in a row.

<!-- screenshot: filters-panel.png -->

## Which statistics can an AI agent or a script get?

The MCP tool `get_statistics` and the `--stats` command count the messages of a query by one
dimension. They return the largest groups first. Months and weekdays come in calendar order
instead.

| `group_by` | Groups the messages by |
|---|---|
| `sender` | The sender address, in lowercase |
| `domain` | The domain of the sender address, such as `example.com` |
| `month` | The month of the date, written `YYYY-MM` and counted in the time zone of the computer |
| `label` | The Gmail label |
| `weekday` | The day of the week, from `1` for Monday to `7` for Sunday, in the same time zone |

The answer holds the `total` number of matching messages and a list of `buckets`, each with a
`key` and a `count`. The `limit` parameter sets the number of buckets. It accepts 1 to 100 and
defaults to 20. For months, the buckets are the most recent months that have messages. A message
with several labels counts once in each of its labels, so the label counts can add up to more than
the total. A message without a date counts in no month and no weekday.

```sh
mbox-viewer --stats "All mail" 'after:2024/01/01' --group-by domain
```

The [Tools reference](/docs/mcp/tools) lists every parameter of `get_statistics`, and the
[command line page](/docs/about/command-line) shows the output of `--stats`.

## What are filters good for?

- Find who sends you the most newsletters with the query `label:"Category Promotions"` and the
  **Top senders** part of the panel.
- Spot the busy months of a project with a query such as `atlas` and the Months strip.
- Check which labels a search touches before you save it as a
  [virtual folder](/docs/search/save-a-search-as-a-folder).
- Let an agent answer "who writes to me most about invoices?" with `get_statistics` instead of
  reading hundreds of messages.
