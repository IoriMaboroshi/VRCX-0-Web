/**
 * Browser stand-in for `@tauri-apps/api/webviewWindow`.
 *
 * See `window.ts`: the empty object makes the optional-call probes in
 * `platform/tauri/webview.ts` fall through to their no-op branches.
 */

export interface WebviewWindowLike {
    [method: string]: unknown;
}

export function getCurrentWebviewWindow(): WebviewWindowLike {
    return {};
}
