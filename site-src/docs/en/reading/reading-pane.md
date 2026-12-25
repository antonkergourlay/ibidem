---
title: The reading pane
description: The reading pane shows the message you select. You can hide it, move between messages with j and k, block remote images and view the original source.
section: reading
order: 1
updated: 2026-12-02
related:
  - reading/attachments
  - reading/threads
  - reading/addresses-and-links
screenshots:
  - file: reading-pane.png
    alt: >-
      Mbox Viewer with the message list on the left and the reading pane on the right, showing
      the subject, a tag, the From, To and Date fields, the body and a conversation of two messages
    caption: >-
      The reading pane shows the selected message to the right of the list. Its conversation
      appears below the body.
faq:
  - q: How do I hide the reading pane?
    a: >-
      Click the **Hide reading pane** button in the top bar, next to **Open**. The same button
      becomes **Show reading pane** and brings the pane back. The setting **Show the reading pane**
      in the **Reading** section of Settings does the same thing.
  - q: How do I open a message when the reading pane is hidden?
    a: >-
      Select the message and press `Enter`, or double-click it. The message then takes the whole width of
      the window instead of the list. Press `Esc` or click **Close (Esc)** to return to the list.
  - q: Which keys move to the next or previous message?
    a: >-
      Press `j` or `↓` for the next message and `k` or `↑` for the previous one. The arrow buttons
      at the top right of the pane do the same, and their tooltips are **Next message (j)** and
      **Previous message (k)**.
  - q: Does opening a message mark it as read?
    a: >-
      No. Mbox Viewer opens the archive read-only and never changes the `.mbox` file. The
      `is:unread` operator relies on the Gmail labels stored in the file, so it returns the same
      messages before and after you read them.
  - q: Why are the images missing from an HTML message?
    a: >-
      Mbox Viewer blocks remote images by default because a sender can use them to learn that you
      opened the message. A banner counts the blocked images. Click **Show images** to load them
      for this message, or **Always show images** to turn blocking off.
  - q: Can a script in an email run in Mbox Viewer?
    a: >-
      No. The HTML of a message is cleaned with DOMPurify and shown in a sandboxed frame that does
      not allow scripts. A content security policy inside the frame also forbids scripts.
  - q: How do I see the raw source of a message?
    a: >-
      Click **Show original** under the header fields. The pane then shows the full source of the
      message as the mbox file stores it. The source includes the envelope line. Click
      **Show message** to go back.
  - q: Why does a very large message show a warning?
    a: >-
      Mbox Viewer parses only the first 64 MiB of a message to keep the app responsive. A message
      larger than that shows the banner "Very large message: only the first 64 MiB were parsed, the
      body may be incomplete."
  - q: Can I reply to or forward a message from Mbox Viewer?
    a: >-
      No. Mbox Viewer does not send mail and has no account. To reply, find the message in your
      mail client, or copy the sender address and write a new message there.
---

The reading pane is the area to the right of the message list where Mbox Viewer shows the message
you select. It shows the subject, the labels, tags and folders of the message, the address
fields, the attachments, the body and the other messages of the same conversation. You can hide
it to give the list the whole window, and nothing you do in it changes the `.mbox` file.

<!-- screenshot: reading-pane.png -->

## What does the reading pane show?

The pane shows the parts of a message from top to bottom in this order.

| Part | What you see |
|---|---|
| Subject | The subject in large type. Search terms are highlighted. A message without a subject shows "(no subject)". |
| Labels | Up to 8 Gmail label chips from the `X-Gmail-Labels` header. |
| Tags | Each tag has a chip with a remove button. The **Add a tag** button follows the chips. |
| Folders | One chip per virtual folder that contains the message. A click on a chip shows that folder. |
| Address fields | **From**, **To**, **Cc**, **Bcc** and **Reply to**, each shown only when the message has it. |
| Date | The full date in your language. Hover over it to read the raw `Date` header. |
| **Show original** | A button that switches to the raw source of the message. |
| Attachments | The list of files with their size and the **Open** and **Save…** buttons. |
| Body | The HTML version is shown when the message has one. Otherwise the plain text version is shown. |
| Conversation | The other messages of the same thread, when there are at least two. |

Both parts have their own pages, one for [attachments](/docs/reading/attachments) and one for
[conversations and threads](/docs/reading/threads).

## How do I show or hide the reading pane?

Use either of these controls:

- the **Hide reading pane** button in the top bar, to the left of **Open**, which becomes
  **Show reading pane** when the pane is hidden;
- the **Show the reading pane** checkbox in the **Reading** section of **Settings**.

When the pane is visible, selecting a message in the list opens it at once. When the pane is
hidden, the list fills the window and selecting a message does not open it. Press `Enter` or
double-click the message to open it full width, then press `Esc` to go back to the list. Mbox Viewer remembers
your choice the next time you start it.

## How do I move from one message to the next?

| Action | Keyboard | Button in the pane |
|---|---|---|
| Next message | `j` or `↓` | **Next message (j)** |
| Previous message | `k` or `↑` | **Previous message (k)** |
| Open the selected message | `Enter` | |
| Close the message | `Esc` | **Close (Esc)** |

The next and previous messages follow the order of the list, so they respect the current search
and sort. When you reach the last loaded message, Mbox Viewer loads the next page of results before
it moves on.

## Why are remote images blocked?

An HTML email can load images from the sender's server. The request tells the sender that you
opened the message, and when you opened it. Mbox Viewer blocks these remote images by default and
shows a banner such as "3 remote images were blocked to protect your privacy." The banner has two
buttons:

- **Show images** loads the remote images of the message you are reading, once;
- **Always show images** turns blocking off for every message.

To block them again, untick **Always show remote images** in the **Reading** section of
**Settings**. Images attached to the message itself (`cid:` images) do not need the Internet, and
Mbox Viewer always shows them.

> Note: Mbox Viewer cleans the HTML of every message with DOMPurify and renders it in a sandboxed
> frame where scripts never run. Forms, embedded frames, audio and video elements are removed
> before display.

## How do I view the original source of a message?

Click **Show original** below the header fields. The body area then shows the message exactly as
it is stored in the mbox file. Every header and every MIME part is visible. Click **Show message** to
return to the normal view. The source view helps when you need a header that the pane does not
show. `Message-ID`, `References` and `X-GM-THRID` are common examples.

## What happens with very large messages?

Mbox Viewer applies limits so that one huge message cannot freeze the app.

| Case | Limit | What the pane does |
|---|---|---|
| Message larger than 64 MiB | Only the first 64 MiB are parsed | A banner says that the body may be incomplete. Attachments are listed over the whole message when it is 256 MiB or smaller, and from its first 64 MiB when it is larger. |
| Body longer than 8 MiB | The text or HTML is cut | The body ends with the marker `[… content truncated …]`. |
| HTML body larger than 5 MB | The HTML is not rendered automatically | The text version is shown with a **Show HTML (may be slow)** button. |
| Inline images | 2 MiB per image, and 200 images or 20 MiB per message | Images beyond these limits are not shown in the body and stay in the attachment list. |

## Which search terms are highlighted?

After a search, Mbox Viewer marks the matching words in the subject and in plain-text bodies.
HTML bodies are shown without highlighting. Highlighting ignores accents and case in the same way
as the search.
