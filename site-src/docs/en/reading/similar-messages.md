---
title: Similar messages
description: The reading pane of Mbox Viewer lists messages similar to the one you read, found from the words of its subject, body and attachments.
section: reading
order: 5
updated: 2026-12-03
published: 2026-12-02
related:
  - reading/reading-pane
  - reading/threads
  - search/attachments-content
  - mcp/tools
screenshots:
  - file: similar-messages.png
    alt: >-
      The reading pane shows the Q3 report that Michael Chen sent. Below its body, the Conversation
      section lists three messages and the Similar messages section lists five messages from other
      conversations.
    caption: >-
      The Similar messages section lists one message per conversation with its sender, its subject
      and its date. A click on one of them opens it.
faq:
  - q: How do I find messages similar to the one I am reading?
    a: >-
      Open the message and scroll to the **Similar messages** section under its body. The section
      lists the messages whose words are closest to it, and a click on one opens it.
  - q: How does Mbox Viewer decide that two messages are similar?
    a: >-
      It compares the distinctive words of the subject, the body, the attachment names and the text
      of the attachments with the rest of the mailbox. Messages that share many of these words come first. When the AI search model
      is installed, the app also compares the topic of the messages.
  - q: Why is a copy of the message missing from the list?
    a: >-
      The list leaves out the message itself, the other messages of its conversation and its
      copies with the same Message-ID, so the results bring something new. The **Conversation**
      section already lists the replies of the thread.
  - q: How many similar messages does the app show?
    a: >-
      The reading pane shows the five closest messages with the closest first. It keeps one message
      per conversation. An AI agent can ask for up to 50 with the MCP tool `search_similar`.
  - q: Why is there no Similar messages section under a message?
    a: >-
      The app hides the section when no other message is close enough. The message is too short or
      uses words that appear nowhere else in the mailbox. A message with only an image or a one-line
      reply often has no close match.
  - q: Does the list depend on my current search?
    a: >-
      No. The app compares the message with the whole mailbox, whatever the query in the search bar.
      Only the mailbox of the open message is searched.
  - q: Are the results sorted by date?
    a: >-
      No. The closest match comes first. The date appears on each line so you can see when each
      message was sent.
  - q: Can I use similar messages from the command line?
    a: >-
      Yes. `mbox-viewer --similar <mailbox> <id>` prints the similar messages of a message, and
      `--json` prints them as JSON. The command line reads the index that the app built.
---

The **Similar messages** section of the reading pane lists the messages that resemble the one you
are reading. It helps you find an older discussion of the same topic, another invoice from the same
supplier or a message that someone sent again under a new subject. Version 0.6.0 added it. The
comparison runs in the index on your computer.

## How do I see similar messages?

1. Select a message in the list.
2. In the reading pane, scroll under the body to the **Similar messages** section.
3. The section lists the closest messages with their sender, subject and date. Click one to open it.

The section shows one message per conversation, the closest one, so that a long thread does not fill
the list. Open that message to see the rest of its conversation.

<!-- screenshot: similar-messages.png -->

The section works like the **Conversation** section described in
[Conversations and threads](/docs/reading/threads). The message you open from it becomes the
selected message, and its own similar messages replace the list.

## How does the app find them?

The app picks the words that best characterise the message. It takes them from the subject, the
body, the attachment names and the text of the attachments, and keeps the words that are frequent in this message and rare in
the rest of the mailbox. It then runs a search with those words and ranks the results by relevance.
Common words such as "hello" or "thanks" weigh almost nothing. A project name or a reference number
weighs a lot.

Three kinds of messages are left out of the results:

- the message itself;
- the other messages of the same conversation, which the **Conversation** section lists in date
  order;
- every message with the same Message-ID, such as a copy filed under another Gmail label.

## What changes with the AI search model?

When the [AI search model](/docs/search/ai-search) is installed and the open message is
prepared, the app builds a second list. That list holds the messages whose topic is closest to
the open message, even when they share few words with it. The app merges the two lists by
reciprocal rank fusion, so a message near the top of both lists comes first. The same messages are
left out, and the model runs on your computer. Without the model, the section works on words only.

## Why is the section missing?

The app hides the **Similar messages** section when no other message is close enough, which happens
when the message offers too few distinctive words. This happens with a message that holds only an image, a one-line reply, or a text whose words
appear nowhere else in the mailbox. Search for a word of the message instead, or use the
[Filters panel](/docs/search/statistics-and-filters) to look at the same sender or month.

## Can an AI agent find similar messages?

Yes. The MCP tool `search_similar` takes a mailbox and a message id and returns the similar
messages as search results. It returns 10 messages by default and 50 at most. The command line offers the same list with
`mbox-viewer --similar <mailbox> <id>`. The [Tools reference](/docs/mcp/tools) gives the
parameters.
