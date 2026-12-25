---
title: Copy addresses and open links
description: Copy an email address from a message or the list in Mbox Viewer, and learn which links open in your browser and which ones the app ignores.
section: reading
order: 4
updated: 2026-12-02
related:
  - reading/reading-pane
  - reading/threads
  - reading/attachments
screenshots:
  - file: context-menu.png
    alt: >-
      Context menu of a message in the Mbox Viewer list, with the Tags submenu open, the Add to
      folder submenu and the Copy sender address item
    caption: >-
      A right-click on a message opens its context menu, which ends with Copy sender address.
faq:
  - q: How do I copy an email address in Mbox Viewer?
    a: >-
      Hover over the address in the **From**, **To**, **Cc**, **Bcc** or **Reply to** field and click
      the **Copy** button that appears next to it. A notification titled "Address copied" confirms
      the copy and shows the address.
  - q: How do I copy the sender of a message without opening it?
    a: >-
      Right-click the message in the list and choose **Copy sender address**. You can also select
      it and press `Shift+F10` or the Menu key to open the same menu.
  - q: What happens when I click a mailto link?
    a: >-
      Mbox Viewer copies the address to the clipboard instead of opening a mail client. The app
      does not send mail, so copying lets you paste the address wherever you write your reply.
  - q: Where do web links open?
    a: >-
      Links that start with `http://` or `https://` open in your default browser, and only when you
      click them. The reading pane itself never navigates to a web page.
  - q: Why does a link do nothing when I click it?
    a: >-
      Mbox Viewer opens only web links and copies only mailto addresses. A link to an anchor inside
      the email or a relative link is ignored. A link with any other scheme, such as `tel:` or
      `file:`, is refused, and in most cases a notice says "This kind of link can't be opened from
      the app."
  - q: Are links in plain-text emails clickable?
    a: >-
      Yes. Mbox Viewer detects addresses that start with `http://`, `https://` or `www.` and email
      addresses in plain-text bodies, and turns them into links. A `www.` address opens over
      `https://`.
  - q: Does clicking a link tell the sender that I read the email?
    a: >-
      It can. The browser contacts the site of the link, and many newsletters add a tracking
      identifier to their links. Mbox Viewer opens nothing until you click, so reading the message
      alone sends no request.
  - q: Why does a copied address look different from the link text?
    a: >-
      Mbox Viewer cleans every address before it copies it. It drops the parameters of a mailto
      link, such as `?subject=`, and removes control and invisible characters. An address longer
      than 2,048 bytes is not copied.
---

Mbox Viewer lets you copy any email address that a message shows. A **Copy** button appears next
to each address in the reading pane, and the context menu of the list has **Copy sender address**.
Web links open in your default browser when you click them. A `mailto:` link copies its address
instead of opening a mail client, because Mbox Viewer does not send mail.

## How do I copy an address from the reading pane?

1. Open the message.
2. Hover over an address in the **From**, **To**, **Cc**, **Bcc** or **Reply to** field.
3. Click the **Copy** button that appears to the right of the address.

A notification titled "Address copied" shows the copied address. The button copies the bare address,
such as `jack.turner@gmail.com`, and leaves out the display name. You can also reach the button with
the `Tab` key, since it becomes visible when it has the keyboard focus.

The same **Copy** button appears in two other places:

- next to each sender in the **Conversation** section at the bottom of the reading pane;
- next to each email address that Mbox Viewer detects in a plain-text body.

## How do I copy the sender from the message list?

Right-click a message in the list and choose **Copy sender address**. It is the last item of the
menu. The menu also opens with `Shift+F10` or the Menu key on the selected message. The item copies the
first address of the **From** field. It is greyed out when the message has no sender address.

<!-- screenshot: context-menu.png -->

## What happens when I click a link?

Mbox Viewer handles each link by its scheme. The reading pane never follows a link by itself.

| Link | What happens on a click |
|---|---|
| `http://…` or `https://…` | The page opens in your default browser. |
| `mailto:…` | The address is copied to the clipboard, and the tooltip "Click to copy the address" says so. |
| Anchor (`#…`) or relative link | Nothing happens. |
| Any other scheme (`tel:`, `file:`, `javascript:` and others) | The link is refused. In most cases a notice says "This kind of link can't be opened from the app." |

The same rules apply when you press `Enter` on a link that has the keyboard focus. In an HTML
email, Mbox Viewer opens the address that the link really points to and ignores the text it shows.
A link that reads "mybank.com" but points elsewhere opens the real target, so check the address in
your browser before you type anything.

> Warning: A link in an archived email can lead to a phishing page or carry a tracking identifier.
> Mbox Viewer contacts no site until you click, but your browser does once you click.

## Which links does Mbox Viewer detect in plain-text emails?

A plain-text body has no real links, so Mbox Viewer looks for patterns and turns them into links.

| Pattern | Example | Link created |
|---|---|---|
| Web address with a scheme | `https://example.com/report` | Opens as written |
| Web address that starts with `www.` | `www.example.com` | Opens as `https://www.example.com` |
| Email address | `olivia@example.com` | A click copies the address, and a **Copy** button sits next to it |

Mbox Viewer trims the punctuation that often follows a link in a sentence. A final period, a comma
or a closing quotation mark stays out of the link. Mbox Viewer keeps a closing parenthesis when the
link contains the matching opening one. Wikipedia addresses often end this way.

## What exactly is copied?

Mbox Viewer cleans every address before it puts it on the clipboard. The rules below apply to
all the places where you can copy one.

- The parameters of a `mailto:` link, such as `?subject=` or `?cc=`, are dropped.
- Percent-encoded characters in a `mailto:` link are decoded.
- Line breaks, control characters and invisible formatting characters are removed.
- Spaces at both ends are trimmed.
- An address longer than 2,048 bytes is not copied at all.

These rules stop a crafted email from slipping hidden characters or extra lines into what you paste.
