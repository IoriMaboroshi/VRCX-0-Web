/**
 * Browser stand-in for `@tauri-apps/api/window`.
 *
 * There is no host window in a browser tab. `getCurrentWindow` returns an
 * empty object on purpose: every call site in `platform/tauri/webview.ts`
 * probes with `typeof current.x === 'function'` first, so an object without
 * methods turns all of them into no-ops and makes `getWindowGeometry()`
 * return `null`.
 */

export class PhysicalPosition {
    readonly x: number;
    readonly y: number;

    constructor(x: number, y: number) {
        this.x = x;
        this.y = y;
    }
}

export class LogicalSize {
    readonly width: number;
    readonly height: number;

    constructor(width: number, height: number) {
        this.width = width;
        this.height = height;
    }
}

export const UserAttentionType = {
    None: 0,
    Critical: 1,
    Informational: 2
} as const;

export interface WindowLike {
    [method: string]: unknown;
}

/**
 * Type-only stand-in for Tauri's `Window`. `platform/tauri/webview.ts` derives
 * its argument types with `Parameters<Window['setSize']>[0]`; the alias makes
 * that resolve against the shim too. Nothing here is ever constructed.
 */
export interface Window {
    setSize(size: LogicalSize): Promise<void>;
    setPosition(position: PhysicalPosition): Promise<void>;
}

export function getCurrentWindow(): WindowLike {
    return {};
}

export async function currentMonitor(): Promise<null> {
    return null;
}

export async function availableMonitors(): Promise<never[]> {
    return [];
}
