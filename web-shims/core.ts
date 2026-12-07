/**
 * Browser stand-in for `@tauri-apps/api/core`.
 *
 * `invoke` posts to the web host's `/api/command`, which speaks the same
 * command names and argument names as the desktop IPC surface. Failures
 * reject with the parsed JSON error payload (not an `Error`), because
 * `normalizePlatformError` recognises structured payloads by shape.
 */

import { ensureToken, forgetToken } from './token';

export type InvokeArgs =
    | Record<string, unknown>
    | number[]
    | ArrayBuffer
    | Uint8Array;

function syntheticFailure(message: string): Record<string, unknown> {
    return { code: 'custom', message };
}

async function failurePayload(response: Response): Promise<unknown> {
    const text = await response.text().catch(() => '');
    if (text) {
        try {
            const parsed: unknown = JSON.parse(text);
            if (
                parsed &&
                typeof parsed === 'object' &&
                !Array.isArray(parsed)
            ) {
                return parsed;
            }
        } catch {
            // Plain-text bodies (401, 404) fall through to a synthetic payload.
        }
    }
    const status = `HTTP ${response.status} ${response.statusText}`.trim();
    return syntheticFailure(text || status);
}

async function invokeAttempt<TReturn>(
    command: string,
    args: InvokeArgs | undefined,
    attempt: number
): Promise<TReturn> {
    const token = await ensureToken();
    const headers: Record<string, string> = {
        'content-type': 'application/json'
    };
    // An open host has no token to send; an empty `Bearer` would still be
    // parsed by the middleware, so the header is simply omitted.
    if (token) {
        headers['authorization'] = `Bearer ${token}`;
    }
    const response = await fetch('/api/command', {
        method: 'POST',
        headers,
        body: JSON.stringify({ command, args: args ?? {} }),
        credentials: 'same-origin'
    });

    if (response.status === 401 && attempt === 0) {
        // The server token changed (or the stored one was never valid): ask
        // again and retry once instead of failing the whole startup.
        forgetToken();
        return invokeAttempt<TReturn>(command, args, attempt + 1);
    }
    if (!response.ok) {
        throw await failurePayload(response);
    }
    return (await response.json()) as TReturn;
}

/**
 * Commands whose desktop side effect has no server meaning in a browser.
 *
 * The host answers `app__open_link` with `null` — it has no shell to hand the
 * URL to — so the web build opens the link itself. Same result for the user,
 * and it keeps every caller in `src/` unchanged.
 *
 * `app__get_clipboard` reads the host clipboard, which only the browser can
 * do. Callers already swallow failures and fall back to an empty string, so a
 * denied permission is not an error worth surfacing.
 */
const BROWSER_COMMANDS: Record<
    string,
    (args: InvokeArgs | undefined) => unknown
> = {
    app__open_link: (args) => {
        const url = (args as { url?: unknown } | undefined)?.url;
        if (typeof url === 'string' && url) {
            window.open(url, '_blank', 'noopener,noreferrer');
        }
        return null;
    },
    app__get_clipboard: async () => {
        try {
            return await navigator.clipboard.readText();
        } catch {
            return '';
        }
    }
};

export async function invoke<TReturn = unknown>(
    command: string,
    args?: InvokeArgs
): Promise<TReturn> {
    const local = BROWSER_COMMANDS[command];
    if (local) {
        return (await local(args)) as TReturn;
    }
    return invokeAttempt<TReturn>(command, args, 0);
}

/**
 * Absolute URL for a host file, served by the backend's `/media/<protocol>/`
 * route. Absolute because `rewriteLocalThemeAssetUrls` resolves the result
 * with `new URL(url, baseCssUrl)`, and query-free because callers append
 * their own `?v=` cache-buster. Authentication rides on the cookie.
 */
export function convertFileSrc(filePath: string, protocol = 'asset'): string {
    return `${window.location.origin}/media/${protocol}/${encodeURIComponent(filePath)}`;
}
