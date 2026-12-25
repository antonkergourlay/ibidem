---
title: Select several messages and drag and drop
description: Select several messages in Mbox Viewer with Cmd or Ctrl click, Shift click or Cmd+A, then tag them or drag them onto a folder or a tag in the sidebar.
section: sort-and-classify
order: 5
updated: 2026-12-03
related:
  - sort-and-classify/tags
  - sort-and-classify/virtual-folders
  - sort-and-classify/export-messages
  - getting-started/keyboard-shortcuts
screenshots:
  - file: context-menu.png
    alt: The context menu of a message shows the open Tags submenu with two tags and the New tag item.
    caption: A right-click on the selection opens the menu with Tags, Add to folder and Copy sender address.
faq:
  - q: How do I select several messages?
    a: >-
      Hold `⌘` on macOS or `Ctrl` on Windows and click each message. Each click adds a message to
      the selection, or removes it if it was already selected.
  - q: How do I select a range of messages?
    a: >-
      Click the first message, then hold `Shift` and click the last one. The app selects every
      message between the two.
  - q: Does Cmd+A select every result of the search?
    a: >-
      No. `⌘A` or `Ctrl+A` selects the messages loaded in the list, which loads 50 at a time as you
      scroll. To act on every result of a search, use **Save to folder**, which has no such limit.
  - q: How do I clear the selection?
    a: >-
      Press `Esc`, or click the cross next to the "selected" counter in the list header. The
      message you selected last stays selected.
  - q: Can I drag messages onto a tag?
    a: >-
      Yes. Drop the messages on a tag in the sidebar and the app applies that tag to all of them.
      Dropping never removes a tag.
  - q: How do I cancel a drag?
    a: >-
      Press `Esc` before you release the button, or release it anywhere outside a folder or a tag.
      Nothing changes in either case.
  - q: Does drag and drop work on a touch screen?
    a: >-
      No. Dragging messages works with a mouse, a trackpad or a pen. A touch on a row selects it,
      and you can then use the context menu.
  - q: Can I drag messages from Mbox Viewer to another app?
    a: >-
      No. Messages can be dropped only on the folders and tags of the sidebar. To copy messages into
      a file, right-click them and use **Export selected messages**.
  - q: What does a right-click do when several messages are selected?
    a: >-
      It opens one menu for the whole selection. Its tags, folders and removal items act on every
      selected message, and the menu is titled "Actions for 3 messages" for assistive tools.
---

Mbox Viewer lets you select several messages and act on all of them at once. Hold `⌘` on macOS or
`Ctrl` on Windows to add messages one by one, hold `Shift` to select a range, or press `⌘A` or
`Ctrl+A` to select every loaded message. You can then tag the selection, add it to a folder, or
drag it onto a folder or a tag in the sidebar.

## How do I select several messages?

| Action | macOS | Windows |
|---|---|---|
| Select one message | Click | Click |
| Add or remove one message | `⌘`-click | `Ctrl`-click |
| Select a range | `Shift`-click | `Shift`-click |
| Select every loaded message | `⌘A` | `Ctrl+A` |
| Clear the selection | `Esc` | `Esc` |

When two or more messages are selected, the list header shows a counter such as "3 selected" with
a cross that clears the selection. A range runs from the message you clicked last to the one you
`Shift`-click.

`⌘A` and `Ctrl+A` work only when the focus is outside a text field. The list loads messages 50 at
a time while you scroll, so these keys select the messages loaded so far. Scroll to the end of the
list first if you want them all.

> Note: To file every result of a search, select nothing. Click **Save to folder** in the list
> header instead. It adds up to 500,000 results to one of your
> [virtual folders](/docs/sort-and-classify/virtual-folders).

## What can I do with the selection?

Right-click any selected message, or press `Shift+F10` or the Menu key. The menu acts on the whole
selection.

| Menu item | Effect |
|---|---|
| **Tags** | Ticks or unticks a tag on every selected message. **New tag…** creates a tag and applies it. |
| **Add to folder** | Adds the selection to a static folder. **New folder…** creates a folder that holds it. |
| **Remove from “Name”** | Takes the selection out of the folder you are viewing. It appears only inside a static folder. |
| **Export selected messages** | Writes the selection into one `.mbox` file or a zip of `.eml` files. See [Export messages](/docs/sort-and-classify/export-messages). |
| **Copy sender address** | Copies the sender address of the message you right-clicked. |

<!-- screenshot: context-menu.png -->

If you right-click a message outside the selection, that message becomes the new selection, as in
the Finder or Explorer. Press `t` to open the
[tag picker](/docs/sort-and-classify/tags) on the selection without the menu.

## How do I drag messages onto a folder or a tag?

1. Select the messages.
2. Press the mouse button on one of them and move the pointer. A small label follows the pointer
   and shows the number of messages.
3. Move over the **Folders** or **Tags** section of the sidebar. The folder or tag under the
   pointer is highlighted.
4. Release the button.

Dropping on a folder adds the messages to it. Dropping on a tag applies the tag to them. In both
cases the app shows a confirmation with the name and the number of messages. A drop never removes a tag
and never takes a message out of a folder.

A [dynamic folder](/docs/sort-and-classify/dynamic-folders) refuses a drop, because its query
decides its messages. The app then shows a hint that says to edit the query.

If you start the drag on a message outside the selection, only that message moves. The drag starts
after the pointer travels 5 pixels, so a plain click still selects. Press `Esc` during the drag to
cancel it.

> Note: Drag and drop works inside the app only. Mbox Viewer opens the mbox file read-only, so
> nothing you drop changes the file itself.

## Does selection work in the sidebar too?

The sidebar has its own way to combine items. A click on a label, a tag or a folder shows only that
item. A `⌘`-click, `Ctrl`-click or `Shift`-click adds the item to the current search, and the
messages must then match every item. This combines searches and does not select messages. Both
sets of keys appear among the [keyboard shortcuts](/docs/getting-started/keyboard-shortcuts).
