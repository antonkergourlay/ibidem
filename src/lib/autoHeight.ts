// Automatic height of the HTML body iframe.
//
// The content of an email may depend on the height of the iframe viewport (newsletter
// boilerplate `html,body{height:100%}`, `min-height:100vh`): enlarging the iframe then enlarges the
// content, which triggers a new measurement… endlessly. This coupling is detected: if, right after a
// resize we caused, the content grew by exactly the same amount, we stop.

export interface HeightTracker {
  /** Height currently applied to the iframe (px). */
  readonly height: number;
  /**
    * New measurement of the content height. `fromObserver`: measurement triggered by the
    * ResizeObserver (hence possibly by our own resize).
    * Returns the height to apply, or `null` if there is nothing to change.
   */
  next(contentHeight: number, fromObserver: boolean): number | null;
  /** Forgets the measurement history (new document loaded in the iframe). */
  reset(): void;
}

export function createHeightTracker(initial: number, max: number): HeightTracker {
  let height = initial;
  let last: { frame: number; content: number } | null = null;
  let resizedByUs = false;

  return {
    get height() {
      return height;
    },
    next(contentHeight, fromObserver) {
      const content = Math.min(max, Math.max(0, Math.ceil(contentHeight)));
      const previous = last;
      last = { frame: height, content };
      const afterOwnResize = fromObserver && resizedByUs;
      if (fromObserver) resizedByUs = false;
      if (content <= 0 || content === height) return null;
      if (afterOwnResize && previous && content > height && height !== previous.frame) {
        const grownBy = content - previous.content;
        const resizedBy = height - previous.frame;
        // The content follows the viewport: do not restart the loop.
        if (Math.abs(grownBy - resizedBy) <= 1) return null;
      }
      height = content;
      resizedByUs = true;
      return height;
    },
    reset() {
      last = null;
      resizedByUs = false;
    },
  };
}

/**
  * End-of-content marker added after the sanitized body (custom element: DOMPurify removes the
  * email's own, and inline `!important` styles resist the email's CSS).
  * `clear:both` places it below floats, which WebKit does not include in `body.scrollHeight`.
 */
export const CONTENT_END_TAG = "mbv-end";
export const CONTENT_END_MARKUP = `<${CONTENT_END_TAG} aria-hidden="true" style="display:block!important;clear:both!important;height:0!important;margin:0!important;padding:0!important;border:0!important"></${CONTENT_END_TAG}>`;

function px(value: string | undefined): number {
  return value ? Number.parseFloat(value) || 0 : 0;
}

/**
  * Height of the content of the iframe document, as independent of the viewport as possible
  * (`documentElement.scrollHeight` is at least the viewport height and would prevent shrinking
  * the iframe): maximum of the bottom of the body (overflow included) and the end marker.
 */
export function measureContentHeight(doc: Document): number {
  const body = doc.body;
  if (!body) return doc.documentElement?.scrollHeight ?? 0;
  const view = doc.defaultView;
  const scrollY = view?.scrollY ?? 0;
  const style = view?.getComputedStyle(body);
  const marginBottom = px(style?.marginBottom);
  const fromBody = body.getBoundingClientRect().top + scrollY + body.scrollHeight + marginBottom;
  const end = body.querySelector(CONTENT_END_TAG);
  const fromEnd = end
    ? end.getBoundingClientRect().bottom + scrollY + px(style?.paddingBottom) + px(style?.borderBottomWidth) + marginBottom
    : 0;
  // +1: scrollHeight rounding (avoids an inner scrollbar for a fraction of a pixel)
  return Math.max(fromBody, fromEnd) + 1;
}
