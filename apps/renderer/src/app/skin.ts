/**
 * The launcher CSP only allows images from 'self' and data: URLs, so remote
 * https skin links (valid for the backend and in-game) cannot be rendered in
 * the UI. Only inline PNG data URLs are used for launcher previews; callers
 * fall back to an initials avatar for anything else.
 */
export function isPreviewableSkinUrl(url: string | null | undefined): boolean {
  return typeof url === 'string' && /^data:image\/png;base64,/i.test(url);
}
