/**
 * The one grid every step uses: a label column beside a content column,
 * stacked when the window is narrow. Spacing is on a 4px scale.
 */
export const ROW = "grid gap-2 py-3 sm:grid-cols-[10rem_minmax(0,1fr)] sm:gap-6";
export const ROW_LABEL = "text-sm font-semibold text-[var(--foreground)] sm:pt-2";
/** Lines content up with the content column when it has no label of its own. */
export const CONTENT_COLUMN = "sm:ps-[11.5rem]";
