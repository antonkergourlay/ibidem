---
title: Keyboard shortcuts
description: This page lists every keyboard shortcut of Mbox Viewer on macOS and Windows for search, the list, selection, tags, menus and dialogs.
section: getting-started
order: 9
updated: 2026-12-08
moved_from:
  - sort-and-classify/keyboard-shortcuts
related:
  - sort-and-classify/multiple-selection
  - sort-and-classify/tags
  - sort-and-classify/virtual-folders
screenshots:
  - file: help-dialog.png
    alt: The Search operators dialog shows a table of operators, examples and meanings.
    caption: Press ? to open the help dialog. Its last part lists the keyboard shortcuts.
faq:
  - q: How do I see the shortcuts inside the app?
    a: >-
      Press `?` or click **Search help** at the bottom of the sidebar. The help dialog lists the
      search operators first and the keyboard shortcuts after them.
  - q: How do I jump to the search field?
    a: >-
      Press `/`. The focus moves to the **Search mail** field, and you can type a query at once.
  - q: How do I move between messages without the mouse?
    a: >-
      Press `j` or `↓` for the next message and `k` or `↑` for the previous one. Press `Enter` to
      open the selected message when the reading pane is hidden.
  - q: What does Esc do?
    a: >-
      `Esc` closes the topmost thing first. It closes a menu, the tag picker, a dialog or the help,
      then it clears a multiple selection, then it closes the open message.
  - q: Which key opens the tag picker?
    a: >-
      Press `t`. The tag picker opens on the selected messages, and you can filter, tick or create
      tags from the keyboard.
  - q: How do I open the context menu from the keyboard?
    a: >-
      Press `Shift+F10` or the Menu key while a message is selected. The menu then opens below
      that message, and the arrow keys move through it.
  - q: Why does a shortcut do nothing?
    a: >-
      Single-letter shortcuts such as `j`, `k`, `t` and `/` are ignored while you type in a text
      field. Press `Esc` or click the message list, then try again.
  - q: Can I change the shortcuts?
    a: >-
      No. The shortcuts are fixed and the app has no setting to change them. The same keys work in
      English and in French.
  - q: What is the shortcut for the Settings?
    a: >-
      Press `⌘,` on macOS or `Ctrl+,` on Windows. The menu item is **Preferences…** in the app menu
      on macOS and **Settings…** in the **File** menu on Windows.
---

Mbox Viewer works from the keyboard. Press `/` to search, `j` and `k` to move through the list,
`t` to tag the selection and `?` to show the help. On macOS the modifier is `⌘`, and on Windows it
is `Ctrl`. The tables below list every shortcut, grouped by the part of the window it acts on.

## Which shortcuts work everywhere?

| Key (macOS) | Key (Windows) | Action |
|---|---|---|
| `⌘O` | `Ctrl+O` | Opens an mbox file. |
| `⌘,` | `Ctrl+,` | Opens the Settings. |
| `/` | `/` | Moves the focus to the search field. |
| `?` | `?` | Opens the help with the operators and the shortcuts. |
| `Esc` | `Esc` | The key closes the help first. It then clears a multiple selection or closes the message. |
| (none) | `F11` | Switches full screen on or off. |

On macOS the **View** menu holds the full screen item with the standard system shortcut.

## How do I move through the message list?

| Key | Action |
|---|---|
| `j` or `↓` | Selects the next message. |
| `k` or `↑` | Selects the previous message. |
| `Enter` | Opens the selected message. |
| `Esc` | Closes the open message. |

When the reading pane is shown, moving the selection also opens the message on the right. When you
reach the end of the loaded messages, the list loads the next 50. The arrows in the reading pane
header carry the same `k` and `j` keys in their tooltips.

## How do I select and classify with the keyboard?

| Key (macOS) | Key (Windows) | Action |
|---|---|---|
| `⌘`-click | `Ctrl`-click | Adds a message to the selection or removes it. |
| `Shift`-click | `Shift`-click | Selects a range of messages. |
| `⌘A` | `Ctrl+A` | Selects every loaded message. |
| `t` | `t` | Opens the tag picker on the selection. |
| `Shift+F10` or Menu key | `Shift+F10` or Menu key | Opens the context menu of the selection. |
| `Esc` | `Esc` | Clears a multiple selection. |

Once you [select several messages](/docs/sort-and-classify/multiple-selection), a tag or folder
action applies to all of them.

## Which keys work in menus and the tag picker?

The context menus, the **Save to folder** menu and the sidebar menus accept these keys:

| Key | Action |
|---|---|
| `↓` and `↑` | Move to the next or previous item. |
| `Home` and `End` | Move to the first or last item. |
| `→` | Opens a submenu, such as **Tags** or **Add to folder**. |
| `←` | Closes the submenu and goes back. |
| `Enter` or `Space` | Activates the item. |
| `Esc` | It closes the submenu first and then the menu. |
| `Tab` | Closes the menu. |

In the tag picker, type to filter the tags. `↓` and `↑` move the highlight, `Enter` ticks or
unticks the highlighted tag, and `Esc` closes the picker. When the text matches no tag, `Enter` on
**Create tag “Name”** creates it and applies it.

<!-- screenshot: help-dialog.png -->

## Which keys work in the sidebar and in dialogs?

| Where | Key | Action |
|---|---|---|
| Sidebar item | `Enter` or `Space` | Shows only that label, tag or folder. |
| Sidebar item | `⌘` or `Ctrl` with `Enter` or `Space` | Adds the item to the current search. `Shift` works too. |
| Name field (new or renamed tag or folder) | `Enter` | Saves the name. |
| Name field | `Esc` | Cancels. |
| Color grid | Arrow keys | Move between the 16 colors. |
| Dialog | `Tab` | Moves between fields and stays inside the dialog. |
| Dialog | `Esc` | Closes the dialog. |
| Search field with suggestions | `↓`, `↑` and `Enter` | Pick a recent search or a sender. |

A click on a tag, a folder or a label works the same way as the keys. Click once to show only that
item, and click it again to show every message.

> Note: The letter shortcuts `j`, `k`, `t`, `/` and `?` do nothing while the focus is in a text
> field. This lets you type those letters in a search or a name.
