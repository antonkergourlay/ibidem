// Fictional data for the mock mode (browser, tests, E2E). No real data.

import type { Address, Attachment, Header, InlineImage, MessageSummary } from "./types";

export const LOGO_PNG =
  "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAEAAAAAUCAIAAACyFKxoAAAAPUlEQVR42mP4P8QBw6gHBo0H5OP3E4lGPTDqgVEPDC8PEK+RWmjUA6MeGFweGC2FRj0w6oHR5vSoB4YwAAD+55C1EJe7UAAAAABJRU5ErkJggg==";

export interface MockMessage {
  summary: MessageSummary;
  text_body: string | null;
  html_body: string | null;
  attachments: Attachment[];
  inline_images: InlineImage[];
  headers: Header[];
  in_reply_to: string | null;
  references: string[];
  date_raw: string | null;
  /** `MessageDetail.truncated`: message larger than 64 MiB, parsed from its beginning only. */
  truncated: boolean;
  /** Text extracted from the attachments at indexing time (v0.6), joined; empty when none. */
  attachment_text?: string;
}

interface SeedAttachment {
  filename: string;
  mime: string;
  size: number;
  cid?: string;
  /** Text the indexer extracts from the attachment (PDF, Office, text…). */
  text?: string;
}

interface Seed {
  thread: string;
  from: Address;
  to: Address[];
  cc?: Address[];
  subject: string;
  /** How many hours ago. */
  hoursAgo: number;
  labels: string[];
  text: string;
  html?: string;
  attachments?: SeedAttachment[];
  /** Simulates a message larger than 64 MiB (truncation banner in the reading pane). */
  truncated?: boolean;
}

const a = (name: string | null, address: string): Address => ({ name, address });

/** Escaping of `html_escape::encode_text` (backend): & < > only. */
const escapeText = (s: string): string => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");

const ME = a("Emma Carter", "emma.carter@gmail.com");
const LIAM = a("Liam Walker", "liam.walker@brightline.example");
const OLIVIA = a("Olivia Bennett", "olivia.bennett@brightline.example");
const NOAH = a("Noah Hughes", "noah.hughes@devcollective.example");
const SOPHIE = a("Sophie Laurent", "sophie.laurent@gmail.com");
const JACK = a("Jack Turner", "jack.turner@gmail.com");
const MICHAEL = a("Michael Chen", "m.chen@northwind.example");
const GRACE = a("Grace Wilson", "grace.wilson@northwind.example");
const CLARA = a("Clara Nguyen", "clara.nguyen@gmail.com");
const MUM = a("Margaret Carter", "margaret.carter@homemail.example");
const LUMEN = a("Lumen Store", "offers@lumen-store.example");
const FORGE = a("Forge", "notifications@forge.example");

const PDF = "application/pdf";
const XLSX = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const JPEG = "image/jpeg";

const LUMEN_HTML = `<!doctype html>
<html><head><meta charset="utf-8"><title>Lumen</title>
<style>
  .wrap{max-width:560px;margin:0 auto;font-family:Georgia,serif;color:#2b2b2b}
  .hero{background:#1f2a44;color:#fff;padding:28px;text-align:center}
  .hero h1{margin:0 0 8px;font-size:28px}
  .cta{display:inline-block;background:#f2c14e;color:#1f2a44;padding:10px 18px;text-decoration:none;font-weight:bold}
  .foot{font-size:12px;color:#777;padding:16px;text-align:center}
</style></head>
<body>
<div class="wrap">
  <p style="text-align:center"><img src="cid:logo@lumen" alt="Lumen" width="64" height="20"></p>
  <div class="hero">
    <h1>30% off the winter collection</h1>
    <p>Merino wool sweaters, scarves and beanies: until Sunday midnight.</p>
    <p><a class="cta" href="https://lumen-store.example/winter?utm_source=mail">Shop the collection</a></p>
  </div>
  <p><img src="https://images.lumen-store.example/winter-2026/banner.jpg" alt="Winter collection" width="560"></p>
  <p>Hi Emma,</p>
  <p>Enjoy <strong>30% off</strong> with the code <code>WINTER30</code>. Free shipping on orders over $49.</p>
  <p onclick="alert('xss')">Free returns within 30 days.</p>
  <script>document.title = "pwned";</script>
  <div class="foot">You are receiving this email because you subscribed to the Lumen newsletter.<br>
  <a href="https://lumen-store.example/unsubscribe">Unsubscribe</a>
  <img src="https://track.lumen-store.example/open.gif?u=42" width="1" height="1" alt=""></div>
</div>
</body></html>`;

const SEEDS: Seed[] = [
  {
    thread: "atlas-kickoff",
    from: LIAM,
    to: [ME],
    cc: [OLIVIA],
    subject: "Kickoff meeting: Atlas project",
    hoursAgo: 30 * 24 + 5,
    labels: ["Inbox", "Important", "Opened", "Projects/Atlas"],
    text: `Hi Emma,

How about the Atlas kickoff meeting on Thursday at 10am in the Summit room?

Agenda:
- scope and milestones for the first quarter
- roles (Olivia on the mockups, you on indexing)
- provisional budget

The draft schedule is attached.

See you Thursday,
Liam`,
    attachments: [
      {
        filename: "Atlas_schedule.xlsx",
        mime: XLSX,
        size: 18_432,
        text: "Milestone Owner Due. Search prototype Emma end of January. Mockup review Olivia every two weeks. Gearbox integration Liam March.",
      },
    ],
  },
  {
    thread: "atlas-kickoff",
    from: ME,
    to: [LIAM],
    cc: [OLIVIA],
    subject: "Re: Kickoff meeting: Atlas project",
    hoursAgo: 30 * 24 + 2,
    labels: ["Sent", "Projects/Atlas"],
    text: `Thursday at 10 works for me. I'll bring a first estimate for indexing the archives.

Emma

> How about the Atlas kickoff meeting on Thursday at 10am in the Summit room?`,
  },
  {
    thread: "atlas-kickoff",
    from: OLIVIA,
    to: [LIAM, ME],
    subject: "Re: Kickoff meeting: Atlas project",
    hoursAgo: 28 * 24,
    labels: ["Inbox", "Opened", "Projects/Atlas"],
    text: `Hi all,

Here are the minutes of the kickoff meeting. Key points: a search prototype delivered at the end of January, mockup reviews every two weeks.

Olivia`,
    attachments: [{ filename: "Atlas_kickoff_minutes.pdf", mime: PDF, size: 142_336 }],
  },
  {
    thread: "lumen-winter",
    from: LUMEN,
    to: [ME],
    subject: "30% off the winter collection ❄️",
    hoursAgo: 5,
    labels: ["Inbox", "Unread", "Category Promotions"],
    text: "30% off the winter collection. Merino wool sweaters, scarves and beanies: until Sunday midnight. Code WINTER30.",
    html: LUMEN_HTML,
    attachments: [{ filename: "logo.png", mime: "image/png", size: 118, cid: "logo@lumen" }],
  },
  {
    thread: "rust-links",
    from: NOAH,
    to: [ME],
    subject: "Useful links for the Rust migration",
    hoursAgo: 2 * 24 + 3,
    labels: ["Inbox", "Opened", "Starred"],
    text: `Hi Emma,

As promised, a few links for the migration:

- the book: https://doc.rust-lang.org/book/
- tantivy (search engine): https://github.com/quickwit-oss/tantivy
- the Tauri 2 guide: www.tauri.app/start/
- the article on inverted indexes: https://en.wikipedia.org/wiki/Inverted_index

For any licensing question, write to support@devcollective.example.

Happy reading!
Noah`,
  },
  {
    thread: "invoice-2024-118",
    from: a("Brightwater Energy", "billing@brightwater-energy.example"),
    to: [ME],
    subject: "Your invoice #2024-118 is ready",
    hoursAgo: 12 * 24,
    labels: ["Inbox", "Opened", "Invoices"],
    text: `Dear Ms. Carter,

Your electricity invoice #2024-118 for $87.40 is now available. It will be debited on the 15th of the month.

Brightwater Energy customer service`,
    // Content-ID not referenced by cid: in the body (Apple Mail style): a real, listed attachment.
    attachments: [
      {
        filename: "Invoice_2024-118.pdf",
        mime: PDF,
        size: 86_016,
        cid: "invoice-2024-118@brightwater-energy.example",
        text: "Brightwater Energy. Invoice 2024-118. Consumption: 412 kilowatt hours. Amount due: $87.40.",
      },
    ],
  },
  {
    thread: "cornwall",
    from: SOPHIE,
    to: [ME, JACK],
    subject: "Weekend in Cornwall 🌊",
    hoursAgo: 9 * 24 + 6,
    labels: ["Inbox", "Opened"],
    text: `Hi you two!

Shall we finally do that weekend in Cornwall we've been talking about for months? I found a cottage near St Ives for the 12th and 13th. Coastal walk on Saturday, farmers' market on Sunday morning.

Love,
Sophie`,
  },
  {
    thread: "cornwall",
    from: JACK,
    to: [SOPHIE, ME],
    subject: "Re: Weekend in Cornwall 🌊",
    hoursAgo: 9 * 24 + 4,
    labels: ["Inbox", "Opened"],
    text: "Count me in! I can drive, there are 4 seats in the car.",
  },
  {
    thread: "cornwall",
    from: ME,
    to: [SOPHIE, JACK],
    subject: "Re: Weekend in Cornwall 🌊",
    hoursAgo: 8 * 24 + 22,
    labels: ["Sent"],
    text: "Great idea, I'll book the cottage tonight. Shall we split the costs three ways?",
  },
  {
    thread: "cornwall",
    from: SOPHIE,
    to: [ME, JACK],
    subject: "Re: Weekend in Cornwall 🌊",
    hoursAgo: 3 * 24 + 2,
    labels: ["Inbox", "Unread", "Starred"],
    text: `Photos from the weekend! The sunrise over the bay was incredible.

Sophie`,
    attachments: [
      { filename: "IMG_2041.jpg", mime: JPEG, size: 2_516_582 },
      { filename: "IMG_2042.jpg", mime: JPEG, size: 2_202_009 },
    ],
  },
  {
    thread: "q3-report",
    from: MICHAEL,
    to: [ME],
    subject: "Q3 report: draft for review",
    hoursAgo: 45 * 24,
    labels: ["Inbox", "Opened", "Important"],
    text: `Hi Emma,

Please find attached the draft of the Q3 report. Could you review the search performance section before Friday? Numbers are in the appendix.

Thanks,
Michael`,
    attachments: [
      {
        filename: "Q3_report_draft.pdf",
        mime: PDF,
        size: 1_258_291,
        text: "Q3 report. Search performance: queries answer in 12 ms at the 95th percentile on a mailbox of one million messages. Appendix: benchmark methodology.",
      },
    ],
  },
  {
    thread: "q3-report",
    from: ME,
    to: [MICHAEL],
    subject: "Re: Q3 report: draft for review",
    hoursAgo: 44 * 24,
    labels: ["Sent"],
    text: "Hi Michael, done. I left comments on slides 4 and 7: the p95 latency figure should be 84 ms, not 48 ms.",
  },
  {
    thread: "q3-report",
    from: MICHAEL,
    to: [ME],
    subject: "Re: Q3 report: draft for review",
    hoursAgo: 43 * 24,
    labels: ["Inbox", "Opened"],
    text: "Thanks Emma, I've updated slides 4 and 7. The final version goes to the board on Monday.",
  },
  {
    thread: "forge-pr-42",
    from: FORGE,
    to: [ME],
    subject: "[atlas/api] Pull request #42: full-text search",
    hoursAgo: 1,
    labels: ["Inbox", "Unread", "Category Updates"],
    text: `liam-walker requested your review on pull request #42.

Adds full-text search (tantivy) with the from:, to:, subject: and has:attachment operators.

View the pull request: https://forge.example/atlas/api/pull/42`,
  },
  {
    thread: "forge-ci-318",
    from: FORGE,
    to: [ME],
    subject: "[atlas/api] CI failed on main (build #318)",
    hoursAgo: 26,
    labels: ["Inbox", "Opened", "Category Updates"],
    text: "Build #318 failed: test index::search_accents (assertion failed). Details: https://forge.example/atlas/api/builds/318",
  },
  {
    thread: "statement-february",
    from: a("Horizon Bank", "no-reply@horizon-bank.example"),
    to: [ME],
    subject: "Your February statement is available",
    hoursAgo: 280 * 24,
    labels: ["Inbox", "Opened", "Invoices"],
    text: "Your February account statement is available in your online banking and attached to this email.",
    attachments: [{ filename: "Statement_2026-02.pdf", mime: PDF, size: 204_800 }],
  },
  {
    thread: "train-boston",
    from: a("Rail Express", "tickets@rail-express.example"),
    to: [ME],
    subject: "Booking confirmation: New York → Boston, Friday 6:04 PM",
    hoursAgo: 20 * 24,
    labels: ["Inbox", "Opened"],
    text: `Your booking is confirmed.

New York Penn Station → Boston South Station, Friday 6:04 PM, car 14, seat 62.
Booking reference: QXT4RM.`,
    attachments: [{ filename: "e-ticket_QXT4RM.pdf", mime: PDF, size: 96_256 }],
  },
  {
    thread: "dentist",
    from: a("Rousseau Dental Care", "appointments@rousseau-dental.example"),
    to: [ME],
    subject: "Reminder: appointment on December 4 at 9:30 AM",
    hoursAgo: 20,
    labels: ["Inbox", "Unread", "Important"],
    text: "This is a reminder of your appointment with Dr. Anne Rousseau on December 4 at 9:30 AM. If you can't make it, please let us know 48 hours in advance.",
  },
  {
    thread: "christmas",
    from: MUM,
    to: [ME],
    subject: "Christmas photos 🎄",
    hoursAgo: 340 * 24,
    labels: ["Inbox", "Opened", "Family"],
    text: `Hi sweetheart,

Here are the photos from Christmas Eve. Your dad finally pulled off the yule log!

Lots of love,
Mum`,
    attachments: [
      { filename: "Christmas_yule_log.jpg", mime: JPEG, size: 3_145_728 },
      { filename: "Christmas_tree.jpg", mime: JPEG, size: 2_831_155 },
    ],
    truncated: true,
  },
  {
    thread: "christmas",
    from: ME,
    to: [MUM],
    subject: "Re: Christmas photos 🎄",
    hoursAgo: 339 * 24,
    labels: ["Sent"],
    text: "Thanks Mum! The yule log looked delicious. Love to you both.",
  },
  {
    thread: "rustconf",
    from: a("RustConf Program Committee", "program@rustconf.example"),
    to: [ME],
    subject: "Your talk proposal has been accepted!",
    hoursAgo: 60 * 24,
    labels: ["Inbox", "Opened", "Starred", "Important"],
    text: `Dear Emma,

Congratulations! Your talk "Searching a million emails in under 100 ms" has been accepted. Please confirm your attendance by replying to this email.

The Program Committee`,
  },
  {
    thread: "kitchen-quote",
    from: a("United Craftsmen", "quotes@united-craftsmen.example"),
    to: [ME],
    subject: "Quote #D-5521: kitchen renovation",
    hoursAgo: 75 * 24,
    labels: ["Inbox", "Opened", "Invoices"],
    text: "Please find attached our quote for your kitchen renovation (countertop, backsplash, electrical work). Valid for 3 months.",
    attachments: [{ filename: "Quote_D-5521.pdf", mime: PDF, size: 312_320 }],
  },
  {
    thread: "gazette-212",
    from: a("The Code Gazette", "weekly@code-gazette.example"),
    to: [ME],
    subject: "Weekly #212: tantivy, Tauri 2 and the art of inverted indexes",
    hoursAgo: 6 * 24,
    labels: ["Inbox", "Unread", "Category Updates"],
    text: `In this issue:

1. Why inverted indexes make search instant
2. Tauri 2: lightweight desktop apps for macOS and Windows
3. Accent folding: "café" = "cafe", "résumé" = "resume"

Read online: https://code-gazette.example/weekly/212`,
  },
  {
    thread: "application-rust",
    from: CLARA,
    to: [ME],
    subject: "Application: Rust developer (ref. 2026-RS-04)",
    hoursAgo: 15 * 24,
    labels: ["Inbox", "Opened", "Recruiting"],
    text: `Hello,

I am applying for the Rust developer position. Please find attached my résumé and cover letter.

Best regards,
Clara Nguyen`,
    attachments: [
      { filename: "Résumé_Clara_Nguyen.pdf", mime: PDF, size: 158_720 },
      { filename: "Cover_letter.pdf", mime: PDF, size: 64_512 },
    ],
  },
  {
    thread: "application-rust",
    from: ME,
    to: [CLARA],
    subject: "Re: Application: Rust developer (ref. 2026-RS-04)",
    hoursAgo: 14 * 24,
    labels: ["Sent", "Recruiting"],
    text: "Hi Clara, thank you for your application and your résumé. Would you be available for an interview on Tuesday or Wednesday?",
  },
  {
    thread: "application-rust",
    from: CLARA,
    to: [ME],
    subject: "Re: Application: Rust developer (ref. 2026-RS-04)",
    hoursAgo: 13 * 24,
    labels: ["Inbox", "Opened", "Recruiting"],
    text: "Hello, Tuesday at 2 PM works for me. Thank you very much!",
  },
  {
    thread: "school-pta",
    from: a("Lincoln Elementary School", "office@lincoln-elementary.example"),
    to: [ME],
    subject: "PTA meeting minutes, November 14",
    hoursAgo: 16 * 24,
    labels: ["Inbox", "Opened", "Family"],
    text: "Dear parents, please find attached the minutes of the PTA meeting. Next meeting: March.",
    attachments: [{ filename: "PTA_minutes.pdf", mime: PDF, size: 98_304 }],
  },
  {
    thread: "pro-network",
    from: a("ProNetwork", "notifications@pronetwork.example"),
    to: [ME],
    subject: "Liam Walker commented on your post",
    hoursAgo: 4 * 24,
    labels: ["Inbox", "Unread", "Category Social"],
    text: 'Liam Walker commented: "Congrats on the talk, can\'t wait to see the demo!"',
  },
  {
    thread: "order-shipped",
    from: a("ShopMarket", "orders@shopmarket.example"),
    to: [ME],
    subject: "Your order #114-2289 has shipped",
    hoursAgo: 7 * 24,
    labels: ["Inbox", "Opened", "Category Updates"],
    text: "Good news! Your order #114-2289 (mechanical keyboard) has shipped and will arrive Thursday. Track it at https://shopmarket.example/track/114-2289",
  },
  {
    thread: "lumen-shipping",
    from: LUMEN,
    to: [ME],
    subject: "Last hours: free shipping",
    hoursAgo: 40 * 24,
    labels: ["Archived", "Category Promotions"],
    text: "Last hours to enjoy free shipping on the whole Lumen store.",
  },
  {
    thread: "atlas-mockups",
    from: OLIVIA,
    to: [ME],
    subject: "Atlas: mockups v2",
    hoursAgo: 22 * 24,
    labels: ["Inbox", "Opened", "Projects/Atlas", "Important"],
    text: `Emma,

Here is v2 of the mockups: central search bar, dense list and reading pane on the right. Let me know what you think before Friday.

Olivia`,
    attachments: [{ filename: "Atlas_mockups_v2.fig", mime: "application/octet-stream", size: 7_130_317 }],
  },
  {
    thread: "atlas-mockups",
    from: ME,
    to: [OLIVIA],
    subject: "Re: Atlas: mockups v2",
    hoursAgo: 21 * 24,
    labels: ["Sent", "Projects/Atlas"],
    text: "Looks great! Just one note: the label chips are a little too large in the list.",
  },
  {
    thread: "atlas-budget",
    from: LIAM,
    to: [ME],
    subject: "Atlas: budget update (confidential)",
    hoursAgo: 18 * 24,
    labels: ["Inbox", "Opened", "Projects/Atlas", "Important", "Starred"],
    text: "Attached is the 2027 provisional budget (R&D included). Please don't share it beyond the project team.",
    attachments: [{ filename: "Atlas_budget_2027.xlsx", mime: XLSX, size: 45_056 }],
  },
  {
    thread: "insurance",
    from: a("Serene Insurance", "contact@serene-insurance.example"),
    to: [ME],
    subject: "2027 renewal notice: home insurance",
    hoursAgo: 25 * 24,
    labels: ["Inbox", "Opened", "Invoices"],
    text: "Your renewal notice for home insurance policy #HB-88213 is available. Annual premium: $312.00.",
    attachments: [{ filename: "Renewal_notice_2027.pdf", mime: PDF, size: 120_832 }],
  },
  {
    thread: "soccer",
    from: JACK,
    to: [ME],
    subject: "Soccer game on Sunday?",
    hoursAgo: 2.5,
    labels: ["Inbox", "Unread"],
    text: "We're putting together a pickup game on Sunday at 11 at Riverside Park, are you in? We're one player short.",
  },
  {
    thread: "soccer",
    from: ME,
    to: [JACK],
    subject: "Re: Soccer game on Sunday?",
    hoursAgo: 1.5,
    labels: ["Sent"],
    text: "I'm in! I'll bring the ball.",
  },
  {
    thread: "security",
    from: a("Account Security", "security@mail-account.example"),
    to: [ME],
    subject: "New sign-in from a Mac",
    hoursAgo: 50 * 24,
    labels: ["Inbox", "Opened", "Important"],
    text: "A new sign-in to your account was detected from a Mac (Boston, MA, USA). If this wasn't you, change your password.",
  },
  {
    thread: "lunch",
    from: GRACE,
    to: [ME],
    subject: "Lunch next week?",
    hoursAgo: 33 * 24,
    labels: ["Inbox", "Opened"],
    text: "Hi Emma! I'll be in Boston next week for the Northwind offsite. Lunch on Wednesday?",
  },
  {
    thread: "lunch",
    from: ME,
    to: [GRACE],
    subject: "Re: Lunch next week?",
    hoursAgo: 33 * 24 - 3,
    labels: ["Sent"],
    text: "With pleasure! There's a lovely café near the harbor, 12:30?",
  },
  {
    thread: "library",
    from: a("Springfield Public Library", "library@springfield-library.example"),
    to: [ME],
    subject: "Your items are due before December 10",
    hoursAgo: 50,
    labels: ["Inbox", "Unread"],
    text: 'Reminder: "The Stranger" and "The Little Prince" are due before December 10.',
  },
  {
    thread: "payslip-november",
    from: a("Brightline HR", "hr@brightline.example"),
    to: [ME],
    subject: "Payslip: November 2026",
    hoursAgo: 30,
    labels: ["Inbox", "Opened", "Invoices"],
    text: "Your November payslip is attached (the document is protected by your date of birth).",
    attachments: [{ filename: "Payslip_2026-11.pdf", mime: PDF, size: 75_776 }],
  },
  {
    thread: "cyrano",
    from: a("Open Stage Box Office", "tickets@open-stage.example"),
    to: [ME],
    subject: 'Your tickets: "Cyrano de Bergerac", Saturday 8:30 PM',
    hoursAgo: 400 * 24,
    labels: ["Archived", "Opened"],
    text: "Thank you for your booking. Your 2 tickets (row F, seats 12-13) are attached.",
    attachments: [{ filename: "cyrano_tickets.pdf", mime: PDF, size: 51_200 }],
  },
  {
    thread: "new-year-2026",
    from: LIAM,
    to: [ME, OLIVIA],
    subject: "Happy New Year 2026 and this year's projects",
    hoursAgo: 335 * 24,
    labels: ["Inbox", "Opened", "Projects/Atlas"],
    text: "Happy New Year to you both! 2026 will be the year of Atlas: the workshops start in January.",
  },
  {
    thread: "wifi",
    from: MUM,
    to: [ME],
    subject: "Wi-Fi password",
    hoursAgo: 520 * 24,
    labels: ["Inbox", "Opened", "Family", "Starred"],
    text: "The new router password is on the fridge. Your brother changed it on Sunday.",
  },
  {
    thread: "cancellation",
    from: ME,
    to: [a(null, "cancel@city-gym.example")],
    subject: "Draft: membership cancellation letter",
    hoursAgo: 10 * 24,
    labels: ["Drafts"],
    text: "Dear Sir or Madam, I would like to cancel my membership effective January 1…",
  },
];

const ARCHIVE_SUBJECTS = [
  "Kickoff: company website",
  "Homepage mockup",
  "Client feedback on v1",
  "Acceptance testing schedule",
  "Go-live on Friday",
  "Deposit invoice (30%)",
  "Project wrap-up",
  "Invitation: team happy hour",
  "Hosting: server renewal",
];

function seedsForArchive(): Seed[] {
  const out: Seed[] = [];
  ARCHIVE_SUBJECTS.forEach((subject, i) => {
    const from = i % 2 === 0 ? LIAM : OLIVIA;
    const base = (2026 - 2019) * 365 * 24 + (ARCHIVE_SUBJECTS.length - i) * 9 * 24;
    out.push({
      thread: `archive-${i}`,
      from,
      to: [ME],
      subject,
      hoursAgo: base,
      labels: ["Archived", "Opened"],
      text: `${subject}.\n\nArchived message from 2019 (company website project).`,
      attachments: i % 3 === 0 ? [{ filename: `document_${i + 1}.pdf`, mime: PDF, size: 40_000 + i * 1000 }] : undefined,
    });
    out.push({
      thread: `archive-${i}`,
      from: ME,
      to: [from],
      subject: `Re: ${subject}`,
      hoursAgo: base - 4,
      labels: ["Sent"],
      text: "Got it, thanks!",
    });
  });
  return out;
}

/** Messages saved as .eml files (no Gmail label: an imported message carries none). */
const FOLDER_SEEDS: ReadonlyArray<Omit<Seed, "labels" | "to">> = [
  {
    thread: "lease",
    from: a("Harbor Lettings", "lettings@harbor.example"),
    subject: "Signed lease agreement",
    hoursAgo: 24 * 400,
    text: "Please find the signed lease attached.\n\nKind regards,\nHarbor Lettings",
    attachments: [{ filename: "lease.pdf", mime: PDF, size: 182_000 }],
  },
  { thread: "lease", from: ME, subject: "Re: Signed lease agreement", hoursAgo: 24 * 399, text: "Received, thank you." },
  {
    thread: "insurance",
    from: a("Northwind Insurance", "contracts@northwind.example"),
    subject: "Your home insurance certificate",
    hoursAgo: 24 * 380,
    text: "Your certificate for the new address is attached.",
    attachments: [{ filename: "certificate.pdf", mime: PDF, size: 64_000 }],
  },
  {
    thread: "movers",
    from: a("Swift Movers", "booking@swiftmovers.example"),
    subject: "Moving day confirmed: 14 March",
    hoursAgo: 24 * 370,
    text: "The team arrives at 8 am. Please keep the hallway clear.",
  },
  {
    thread: "deposit",
    from: a("Harbor Lettings", "lettings@harbor.example"),
    subject: "Deposit protection reference",
    hoursAgo: 24 * 360,
    text: "Your deposit is protected under reference HL-20931.",
  },
  {
    thread: "broadband",
    from: a("Fibrelink", "welcome@fibrelink.example"),
    subject: "Broadband installation booked",
    hoursAgo: 24 * 350,
    text: "An engineer will visit between 1 pm and 5 pm.",
  },
];

function seedsForFolder(count: number): Seed[] {
  return FOLDER_SEEDS.slice(0, Math.max(1, count)).map((s) => ({ ...s, to: [s.from === ME ? LIAM : ME], labels: [] }));
}

/**
 * Messages of a Maildir folder: the top-level `cur/` and `new/` give the label Inbox, the Maildir++
 * subfolders `.Sent` and `.Archive.2020` the labels Sent and Archive/2020 (v0.8).
 */
function seedsForMaildir(): Seed[] {
  return FOLDER_SEEDS.map((s, i) => ({
    ...s,
    to: [s.from === ME ? LIAM : ME],
    labels: [s.from === ME ? "Sent" : i < 3 ? "Inbox" : "Archive/2020"],
  }));
}

function rfc2822(d: Date): string {
  return d.toUTCString().replace("GMT", "+0000");
}

function formatAddr(addr: Address): string {
  return addr.name ? `"${addr.name}" <${addr.address ?? ""}>` : (addr.address ?? "");
}

/**
 * `labelHeader`: the Gmail label header of a Takeout export. Off for a Maildir import, whose label
 * header (`X-Mbox-Viewer-Labels`, written by the import) is never shown as a user header.
 */
function build(seeds: Seed[], domain: string, now: number, labelHeader = true): MockMessage[] {
  const threadRoots = new Map<string, string>();
  const lastInThread = new Map<string, string>();
  return seeds.map((s, id) => {
    const date = Math.floor(now / 1000 - s.hoursAgo * 3600);
    const messageId = `<m${id}.${s.thread}@${domain}>`;
    const root = threadRoots.get(s.thread) ?? messageId;
    threadRoots.set(s.thread, root);
    const parent = lastInThread.get(s.thread) ?? null;
    lastInThread.set(s.thread, messageId);
    // Like the backend: `is_inline` = image whose Content-ID is referenced by `cid:` in the HTML.
    const attachments: Attachment[] = (s.attachments ?? []).map((att, index) => ({
      index,
      filename: att.filename,
      mime_type: att.mime,
      size: att.size,
      content_id: att.cid ? `<${att.cid}>` : null,
      is_inline: Boolean(att.cid && att.mime.startsWith("image/") && s.html?.includes(`cid:${att.cid}`)),
    }));
    const listed = attachments.filter((att) => !att.is_inline);
    const inline_images: InlineImage[] = attachments
      .filter((att) => att.is_inline && att.content_id)
      .map((att) => ({ content_id: att.content_id ?? "", mime_type: att.mime_type, data_url: LOGO_PNG }));
    const body = s.text;
    const size = body.length + (s.html?.length ?? 0) + attachments.reduce((n, att) => n + att.size, 0) + 900;
    const dateRaw = rfc2822(new Date(date * 1000));
    const headers: Header[] = [
      { name: "From", value: formatAddr(s.from) },
      { name: "To", value: s.to.map(formatAddr).join(", ") },
      ...(s.cc?.length ? [{ name: "Cc", value: s.cc.map(formatAddr).join(", ") }] : []),
      { name: "Subject", value: s.subject },
      { name: "Date", value: dateRaw },
      { name: "Message-ID", value: messageId },
      ...(parent ? [{ name: "In-Reply-To", value: parent }] : []),
      ...(labelHeader ? [{ name: "X-Gmail-Labels", value: s.labels.join(",") }] : []),
      { name: "MIME-Version", value: "1.0" },
      {
        name: "Content-Type",
        value: attachments.length ? "multipart/mixed; boundary=mock" : s.html ? "text/html; charset=utf-8" : "text/plain; charset=utf-8",
      },
    ];
    const attachmentText = (s.attachments ?? [])
      .map((att) => att.text ?? "")
      .filter(Boolean)
      .join("\n");
    const summary: MessageSummary = {
      id,
      message_id: messageId,
      thread_id: root,
      date,
      from: [s.from],
      to: s.to,
      cc: s.cc ?? [],
      subject: s.subject,
      // like the backend (html_escape::encode_text): plain-text preview, HTML-escaped
      preview: escapeText(body.replace(/\s+/g, " ").trim().slice(0, 160)),
      snippet: null,
      has_attachment: listed.length > 0,
      attachment_count: listed.length,
      attachment_names: listed.map((att) => att.filename ?? ""),
      labels: s.labels,
      size,
      // filled in by the annotations layer (mock.ts), like the backend state layer
      tag_ids: [],
      folder_ids: [],
    };
    return {
      summary,
      text_body: body,
      html_body: s.html ?? null,
      attachments,
      inline_images,
      headers,
      in_reply_to: parent,
      references: parent ? [root] : [],
      date_raw: dateRaw,
      truncated: s.truncated ?? false,
      attachment_text: attachmentText,
    };
  });
}

export function buildMainMessages(now: number): MockMessage[] {
  return build(SEEDS, "mail.example", now);
}

export function buildArchiveMessages(now: number): MockMessage[] {
  return build(seedsForArchive(), "archives.example", now);
}

/** Messages imported from .eml / .emlx files: `count` messages (at least 1, at most the demo set). */
export function buildFolderMessages(now: number, count: number = FOLDER_SEEDS.length): MockMessage[] {
  return build(seedsForFolder(count), "home.example", now);
}

/** Messages imported from a Maildir folder, labelled after their subfolder (v0.8). */
export function buildMaildirMessages(now: number): MockMessage[] {
  return build(seedsForMaildir(), "home.example", now, false);
}

export const MAIN_MAILBOX_PATH = "/Users/emma/Takeout/Mail/All mail.mbox";
export const ARCHIVE_MAILBOX_PATH = "/Users/emma/Archives/Projects 2019.mbox";
/** Folder "chosen" by `pickFolder`: .eml files saved from a mail client. */
export const FOLDER_MAILBOX_PATH = "/Users/emma/Documents/Exported messages";
/** Gmail Takeout zip holding two mbox entries (v0.8, matched by file name, like a dropped file). */
export const TAKEOUT_ZIP_PATH = "/Users/emma/Downloads/Takeout.zip";
/** The two zip files of a split Takeout export, each holding one part of the same mbox (v0.8). */
export const SPLIT_ZIP_PATHS: readonly string[] = [
  "/Users/emma/Downloads/takeout-20261130T091500Z-001.zip",
  "/Users/emma/Downloads/takeout-20261130T091500Z-002.zip",
];
/** A gzip-compressed mbox file (v0.8). */
export const GZIP_MAILBOX_PATH = "/Users/emma/Archives/Old mail.mbox.gz";
/** A Maildir folder (v0.8): the mock takes any folder whose name contains "maildir" as one. */
export const MAILDIR_MAILBOX_PATH = "/Users/emma/Mail/Maildir";
