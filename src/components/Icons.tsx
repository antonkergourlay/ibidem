// Inline SVG icons (16 px, stroke). Decorative: aria-hidden, the label is carried by the button.

import type { ReactNode, SVGProps } from "react";

type IconProps = SVGProps<SVGSVGElement> & { size?: number };

function Svg({ size = 16, children, ...rest }: IconProps & { children: ReactNode }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 16 16"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
      focusable="false"
      {...rest}
    >
      {children}
    </svg>
  );
}

export const SearchIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="7" cy="7" r="4.5" />
    <path d="M10.5 10.5 14 14" />
  </Svg>
);
export const FilterIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 4.5h12M4.5 8h7M6.75 11.5h2.5" />
  </Svg>
);
export const CloseIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 4l8 8M12 4l-8 8" />
  </Svg>
);
export const ChevronDownIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 6l4 4 4-4" />
  </Svg>
);
export const ChevronUpIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 10l4-4 4 4" />
  </Svg>
);
export const PaperclipIcon = ({ className = "", ...p }: IconProps) => (
  <Svg {...p} className={`clip-icon ${className}`}>
    <path d="M13 7.5 8.2 12.3a3 3 0 0 1-4.3-4.2l5-5a2 2 0 0 1 2.9 2.8L7 10.7a1 1 0 0 1-1.4-1.4L10 5" />
  </Svg>
);
export const StarIcon = ({ filled, ...p }: IconProps & { filled?: boolean }) => (
  <Svg {...p} fill={filled ? "currentColor" : "none"}>
    <path d="M8 2.2l1.8 3.6 4 .6-2.9 2.8.7 4L8 11.3 4.4 13.2l.7-4L2.2 6.4l4-.6z" />
  </Svg>
);
export const InboxIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 9.5V13h12V9.5M2 9.5 4 3h8l2 6.5M2 9.5h3.5l1 1.5h3l1-1.5H14" />
  </Svg>
);
export const SendIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M14 2 7 9M14 2l-4.5 12-2.5-5-5-2.5z" />
  </Svg>
);
export const TagIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 2h5.5L14 8.5 8.5 14 2 7.5z" />
    <circle cx="5" cy="5" r="0.8" fill="currentColor" stroke="none" />
  </Svg>
);
export const ImportantIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2.5 3.5h8l3 4.5-3 4.5h-8l3-4.5z" />
  </Svg>
);
export const DraftIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M10.5 2.5l3 3L6 13H3v-3z" />
  </Svg>
);
export const MailboxIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="2" y="3.5" width="12" height="9" rx="1.5" />
    <path d="M2.5 4.5 8 9l5.5-4.5" />
  </Svg>
);
/** An mbox file: several messages stacked (the plain envelope stands for a single message). */
export const MboxIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="1.5" y="5" width="11" height="8" rx="1.3" />
    <path d="M2 6 7 9.6 12 6" />
    <path d="M4 3h9.2a1.3 1.3 0 0 1 1.3 1.3v6.2" />
  </Svg>
);
export const PlusIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M8 3v10M3 8h10" />
  </Svg>
);
export const MoreIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="3.5" cy="8" r="0.9" fill="currentColor" stroke="none" />
    <circle cx="8" cy="8" r="0.9" fill="currentColor" stroke="none" />
    <circle cx="12.5" cy="8" r="0.9" fill="currentColor" stroke="none" />
  </Svg>
);
export const HelpIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="8" cy="8" r="6" />
    <path d="M6.3 6.2a1.8 1.8 0 0 1 3.5.5c0 1.2-1.8 1.5-1.8 2.6" />
    <circle cx="8" cy="11.4" r="0.6" fill="currentColor" stroke="none" />
  </Svg>
);
export const SunIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="8" cy="8" r="2.8" />
    <path d="M8 1.3v1.4M8 13.3v1.4M1.3 8h1.4M13.3 8h1.4M3.3 3.3l1 1M11.7 11.7l1 1M3.3 12.7l1-1M11.7 4.3l1-1" />
  </Svg>
);
export const MoonIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M13.6 9.6A6 6 0 0 1 6.4 2.4a6 6 0 1 0 7.2 7.2z" />
  </Svg>
);
export const GearIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="8" cy="8" r="2" />
    <path d="M6.9 1.6h2.2l.4 1.8 1.2.7 1.8-.6 1.1 1.9-1.4 1.3v1.4l1.4 1.3-1.1 1.9-1.8-.6-1.2.7-.4 1.8H6.9l-.4-1.8-1.2-.7-1.8.6-1.1-1.9 1.4-1.3V7.3L2.4 6l1.1-1.9 1.8.6 1.2-.7z" />
  </Svg>
);
export const FolderOpenIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 12.5V4a1 1 0 0 1 1-1h3l1.5 1.5H12a1 1 0 0 1 1 1V7M2 12.5 4 7h11l-2 5.5z" />
  </Svg>
);
export const PaneIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="2" y="3" width="12" height="10" rx="1.5" />
    <path d="M9 3v10" />
  </Svg>
);
export const FileIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 2h5l3 3v9H4z" />
    <path d="M9 2v3h3" />
  </Svg>
);
export const DownloadIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M8 2.5v8M4.5 7 8 10.5 11.5 7M3 13.5h10" />
  </Svg>
);
export const ExternalIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M9 2.5h4.5V7M13.5 2.5 7.5 8.5M12 9.5V13a.5.5 0 0 1-.5.5h-8A.5.5 0 0 1 3 13V5a.5.5 0 0 1 .5-.5H7" />
  </Svg>
);
export const WarningIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M8 2.5 14 13H2z" />
    <path d="M8 6.5v3" />
    <circle cx="8" cy="11.2" r="0.6" fill="currentColor" stroke="none" />
  </Svg>
);
export const CodeIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5" />
  </Svg>
);
export const ImageIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="2" y="3" width="12" height="10" rx="1.5" />
    <circle cx="5.5" cy="6.5" r="1" />
    <path d="M14 11 10.5 7.5 4 13" />
  </Svg>
);
export const FolderIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 4.5a1 1 0 0 1 1-1h3.2l1.4 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" />
  </Svg>
);
/** Maildir folder: a folder holding stacked messages (cur/, new/). */
export const MaildirIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 4.5a1 1 0 0 1 1-1h3.2l1.4 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" />
    <path d="M5 8.2h6M5 10.4h4" />
  </Svg>
);
/** Zip archive: a box with a zipper. */
export const ArchiveIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="2.5" y="1.5" width="11" height="13" rx="1.3" />
    <path d="M8 1.5v1.3M8 4.2v1.3M8 6.9v1.3" />
    <rect x="6.8" y="9.4" width="2.4" height="2.8" rx="0.6" />
  </Svg>
);
/** Compressed file (.gz): a page with a zipper. */
export const CompressedFileIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 1.5h5.5l3 3V14a.5.5 0 0 1-.5.5H4a.5.5 0 0 1-.5-.5V2a.5.5 0 0 1 .5-.5z" />
    <path d="M9.5 1.5v3h3" />
    <path d="M7 3.6v1.2M7 6.2v1.2" />
    <rect x="5.9" y="9" width="2.2" height="2.6" rx="0.6" />
  </Svg>
);
export const FolderPlusIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 4.5a1 1 0 0 1 1-1h3.2l1.4 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z" />
    <path d="M8 7.2v3.6M6.2 9h3.6" />
  </Svg>
);
export const CopyIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="5.5" y="5.5" width="8" height="8" rx="1.5" />
    <path d="M10.5 5.5V4a1.5 1.5 0 0 0-1.5-1.5H4A1.5 1.5 0 0 0 2.5 4v5A1.5 1.5 0 0 0 4 10.5h1.5" />
  </Svg>
);
export const CheckIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M3.5 8.5 6.5 11.5 12.5 4.5" />
  </Svg>
);
export const DashIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 8h8" />
  </Svg>
);
export const ChevronRightIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M6 4l4 4-4 4" />
  </Svg>
);
/** Dynamic folder (saved search): a folder with a magnifying glass. */
export const DynamicFolderIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M7 13H3a1 1 0 0 1-1-1V4.5a1 1 0 0 1 1-1h3.2l1.4 1.5H13a1 1 0 0 1 1 1v2" />
    <circle cx="11" cy="10.5" r="2" />
    <path d="M12.5 12 14 13.5" />
  </Svg>
);
export const RefreshIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M13 8a5 5 0 1 1-1.5-3.6" />
    <path d="M13 2.5v3h-3" />
  </Svg>
);
/** Meaning search (local model): two sparkles. */
export const MeaningIcon = ({ className = "", ...p }: IconProps) => (
  <Svg {...p} className={`ai-icon ${className}`}>
    <path d="M6.5 2.5 7.6 5.9 11 7 7.6 8.1 6.5 11.5 5.4 8.1 2 7l3.4-1.1z" />
    <path d="M12 10v3.5M10.25 11.75h3.5" />
  </Svg>
);
/** People directory: two people. */
export const PeopleIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="6" cy="5.5" r="2.25" />
    <path d="M1.75 13.5a4.25 4.25 0 0 1 8.5 0" />
    <path d="M10.5 3.4a2.25 2.25 0 0 1 0 4.2M12 9.6a4.25 4.25 0 0 1 2.25 3.9" />
  </Svg>
);
export const ArrowLeftIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M13 8H3M7 4 3 8l4 4" />
  </Svg>
);
/** Chat: a speech bubble. */
export const ChatIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2.5 4.5a2 2 0 0 1 2-2h7a2 2 0 0 1 2 2v4a2 2 0 0 1-2 2H7.5l-3 3v-3a2 2 0 0 1-2-2z" />
  </Svg>
);
/** Notebook: a bookmark, filled once the text is kept. */
export const KeepIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M4 2.5h8v11L8 10.25 4 13.5z" />
  </Svg>
);
export const KeptIcon = (p: IconProps) => (
  <Svg {...p} fill="currentColor">
    <path d="M4 2.5h8v11L8 10.25 4 13.5z" />
  </Svg>
);
export const TrashIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2.75 4.25h10.5M6 4.25v-1.5h4v1.5M4 4.25l.6 9h6.8l.6-9M6.75 7v3.5M9.25 7v3.5" />
  </Svg>
);
/** Summary of the open email: lines that get shorter. */
export const SummaryIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2.5 4h11M2.5 8h7.5M2.5 12h4.5" />
  </Svg>
);
/** Summary of a whole conversation: two messages, one behind the other. */
export const ThreadIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M5 3h8.5v6.5M2.5 5.5h8.5v7H2.5zM5 8.25h3.5M5 10.25h2" />
  </Svg>
);
/** Chat: send. */
export const ArrowUpIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M8 13V3M3.75 7.25 8 3l4.25 4.25" />
  </Svg>
);
/** Dictation. */
export const MicIcon = (p: IconProps) => (
  <Svg {...p}>
    <rect x="5.75" y="1.75" width="4.5" height="7.5" rx="2.25" />
    <path d="M3.25 7.5a4.75 4.75 0 0 0 9.5 0M8 12.25v2" />
  </Svg>
);
/** Chat: stop. */
export const StopIcon = (p: IconProps) => (
  <Svg {...p} fill="currentColor">
    <rect x="4.5" y="4.5" width="7" height="7" rx="1" />
  </Svg>
);
/** Chat: new conversation. */
export const NewChatIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M8.5 3H4.5a1.5 1.5 0 0 0-1.5 1.5v7A1.5 1.5 0 0 0 4.5 13h7a1.5 1.5 0 0 0 1.5-1.5v-4M7 9l.5-2 5-5 1.5 1.5-5 5z" />
  </Svg>
);
/** Zoom of the open message. */
export const ZoomOutIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="7" cy="7" r="4.5" />
    <path d="M10.5 10.5 14 14M5.25 7h3.5" />
  </Svg>
);
export const ZoomInIcon = (p: IconProps) => (
  <Svg {...p}>
    <circle cx="7" cy="7" r="4.5" />
    <path d="M10.5 10.5 14 14M5.25 7h3.5M7 5.25v3.5" />
  </Svg>
);
/** Two arrows between two edges: fit to the width. */
export const ZoomFitIcon = (p: IconProps) => (
  <Svg {...p}>
    <path d="M2 3v10M14 3v10M4.5 8h7M6.25 6.25 4.5 8l1.75 1.75M9.75 6.25 11.5 8 9.75 9.75" />
  </Svg>
);
