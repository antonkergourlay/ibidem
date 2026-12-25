---
title: Tag messages
description: Tag messages in Mbox Viewer with a name and one of 16 colors, then find them with tag:"Name". The mbox file is never modified.
section: sort-and-classify
order: 1
updated: 2026-12-06
related:
  - sort-and-classify/virtual-folders
  - sort-and-classify/multiple-selection
  - getting-started/keyboard-shortcuts
  - mcp/claude-desktop
  - command-line/tags-and-folders
screenshots:
  - file: tag-picker.png
    alt: The tag picker opens under a selected message and shows a filter field and the tags Client Atlas and To review.
    caption: Press t to open the tag picker on the selected messages.
  - file: context-menu.png
    alt: The context menu of a message shows the open Tags submenu with two tags and the New tag item.
    caption: The Tags submenu of the context menu shows one checkbox per tag.
  - file: sidebar.png
    alt: The sidebar shows the Mailboxes, Labels, Folders and Tags sections with a message count next to each item.
    caption: The Tags section of the sidebar shows each tag with its color and its message count.
faq:
  - q: What is a tag in Mbox Viewer?
    a: >-
      A tag is a name and a color that you attach to messages. A message can carry several tags,
      and each mailbox has its own list of tags. The mbox file itself never changes.
  - q: How many colors can a tag have?
    a: >-
      You can choose one of 16 colors for each tag. The palette runs from Red to Rose, and you can
      change the color later with **Change color** in the tag's menu.
  - q: How do I find every message with a tag?
    a: >-
      Click the tag in the **Tags** section of the sidebar. The app runs the search `tag:"Name"`
      and lists the matching messages. You can type the same operator yourself and combine it with
      any other operator.
  - q: How do I find messages without a tag?
    a: >-
      Put a minus sign before the operator. The search `-tag:"To review"` returns every message
      that does not carry that tag.
  - q: Are tags lost when the mailbox is reindexed?
    a: >-
      No. Tags are stored apart from the index and are tied to the Message-ID header of each
      message, so they survive a reindex. They also survive a change to the file, such as new
      messages added before the old ones.
  - q: Can I use the same tags in several mailboxes?
    a: >-
      No. Each mailbox has its own tags, and a tag created in one mailbox does not appear in the
      others. You can create a tag with the same name in each mailbox.
  - q: Which characters are allowed in a tag name?
    a: >-
      A tag name can hold up to 60 characters, spaces included. It cannot contain quotation marks
      or control characters, and it must be unique in its mailbox without regard to case.
  - q: What happens to the messages when I delete a tag?
    a: >-
      The messages stay in the mailbox. The app removes the tag from every message after you
      confirm, and the confirmation dialog tells you how many messages carry it.
  - q: Can I export my tags?
    a: >-
      No. The app has no export for tags, and an export of messages does not include them. They live
      in `annotations/<mailbox id>.json` inside the app data folder, and you can back up that folder.
  - q: Can an AI agent add tags?
    a: >-
      Yes, if you allow it. In **Settings**, the **MCP server (AI agents)** section has an option
      named **Allow changes to tags and folders**. The agent can tag messages only while that
      option is on.
  - q: Can I tag messages from a script?
    a: >-
      Yes. The command `--create-tag` creates a tag, and `--add-tag` puts it on the messages that
      match `--query`, on a list of `--ids` or on the messages of a `--folder`. Add `--dry-run`
      first to see how many messages match. These commands work while the app is open, and the app
      shows the change at its next read.
---

A tag is a colored label that you add to messages to classify them without touching the mbox
file. Each tag has a name and one of 16 colors. A message can carry several tags. You create and
apply tags from the sidebar, from the context menu of a message, from the tag picker (press `t`)
or from the reading pane. A click on a tag in the sidebar lists every message that carries it.

## How do I create a tag?

You can create a tag in four places. Each one gives the same result.

| Where | What you do |
|---|---|
| Sidebar | Click the **+** button of the **Tags** section (its tooltip reads **New tag**). Type the name, pick a color in the grid and press `Enter`. |
| Context menu | Right-click a message, open **Tags** and choose **New tag…**. The **New tag** dialog asks for a name and a color, then applies the tag to the selected messages. |
| Tag picker | Select messages and press `t`. Type a name that does not exist yet and choose **Create tag “Name”**. |
| Reading pane | Click **Add a tag** under the subject, then type the new name in the picker. |

The picker gives a new tag the first color that no other tag uses. You can change it later.

Names follow these rules:

- A name holds at most 60 characters.
- A name is unique in its mailbox, and case does not count, so "Atlas" and "atlas" clash.
- A name cannot contain quotation marks or control characters. This keeps `tag:"Name"` valid in
  a search.

You can create tags while a mailbox is still indexing for the first time. You can apply them only
once the mailbox is ready.

## How do I tag messages?

1. Select one message. Hold `⌘` or `Ctrl` while you click to
   [select several messages](/docs/sort-and-classify/multiple-selection).
2. Press `t`, or right-click the selection and open **Tags**.
3. Tick each tag you want. The menu stays open, so you can tick several tags in a row.

<!-- screenshot: tag-picker.png -->

The tag picker has a **Find or create a tag** field. Type a few letters to filter the list, move
with the arrow keys and press `Enter` to tick or untick the highlighted tag. Press `Esc` to close
it.

When only some of the selected messages carry a tag, its checkbox shows a dash. Choosing it then
adds the tag to every selected message.

You can also drag messages onto a tag in the sidebar. The app applies the tag and shows a
confirmation with the tag name and the number of messages.

<!-- screenshot: context-menu.png -->

## How do I remove a tag from a message?

Untick the tag in the **Tags** submenu or in the tag picker. In the reading pane, each tag appears
as a colored chip under the subject. Click the small cross on a chip to remove that tag from the
message.

## How do I find tagged messages?

Click a tag in the **Tags** section of the sidebar. The search bar then holds `tag:"Name"` and the
list shows the messages with that tag. Click the tag again to show every message.

To combine items, hold `⌘` on macOS or `Ctrl` on Windows, or hold `Shift`, while you click. The
app adds the item to the current search, and a message must match all of them. You can type the
operator yourself as well:

| Search | Finds |
|---|---|
| `tag:"Client Atlas"` | Messages with the tag Client Atlas |
| `-tag:"To review"` | Messages without the tag To review |
| `tag:"Client Atlas" has:attachment` | Messages tagged Client Atlas that have an attachment |
| `tag:"Client Atlas" tag:"To review"` | Messages that carry both tags |
| `tag:Invoices OR tag:Receipts` | Messages that carry either tag |

A name with a space needs quotation marks. If no tag has the name you typed, the app shows the
warning "Unknown tag" and the search returns no message.

In the message list, each row shows up to 3 colored dots for its tags, followed by "+n" when the
message has more.

<!-- screenshot: sidebar.png -->

## How do I rename, recolor or delete a tag?

Right-click the tag in the sidebar, or click its **…** button, which appears when the pointer is
over the row. The menu offers these items:

| Item | Effect |
|---|---|
| **Rename** | Edits the name in place. `Enter` saves and `Esc` cancels. |
| **Change color** | Opens the 16 colors. The current one is ticked. |
| **Delete…** | Asks for confirmation, then removes the tag from every message. |

Renaming a tag also updates the stored search of every virtual folder that mentions it, so
**Run the original search again** keeps working. Deleting a tag never deletes a message.

## Where are tags stored?

Tags are stored outside the mbox file and outside the index, in one JSON file per mailbox:

| System | Folder |
|---|---|
| macOS | `~/Library/Application Support/com.mboxviewer.viewer/annotations/` |
| Windows | `%LOCALAPPDATA%\com.mboxviewer.viewer\annotations\` |

The app identifies a message by its Message-ID header. A message without one gets a fingerprint
of its content instead. Tags therefore survive a reindex, a moved file and a renamed file. Two
messages that share a Message-ID share their tags too.

> Warning: The index can always be rebuilt, but the `annotations` folder cannot. Back it up if
> your tags matter to you.

When you remove a mailbox from the sidebar, the app sets its tags aside in
`annotations/removed/`. They come back if you open the same file again.
