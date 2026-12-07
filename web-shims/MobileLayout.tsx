/**
 * Phone layout for the web build.
 *
 * The desktop shell is a three-column window: a navigation rail, the routed
 * page, and a resizable friends panel. On a phone that is unusable — the rail
 * and the friends panel each take a third of the width, the title bar's action
 * row overflows, and the status bar lands under the system gesture bar.
 *
 * This shell replaces it below 768px: one full-width column and a bottom tab
 * bar. Above 768px `AppShellLayout` renders unchanged, so the desktop layout
 * carries no risk from this file.
 *
 * The routed pages are reused as-is. Only the frame around them differs.
 */
import {
    BellIcon,
    MinusIcon,
    MonitorIcon,
    MoonIcon,
    MoreHorizontalIcon,
    PlusIcon,
    RssIcon,
    SettingsIcon,
    SunIcon,
    UsersIcon
} from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { useTranslation } from 'react-i18next';
import { Outlet, useLocation, useNavigate } from 'react-router';

import { SidePanel } from '@/components/sidebar/SidePanel';
import { cn } from '@/lib/utils';
import { setThemeModePreference } from '@/services/preferencesService';
import { useShellStore, type ThemeMode } from '@/state/shellStore';
import { useVrcNotificationStore } from '@/state/vrcNotificationStore';

const MOBILE_BREAKPOINT = 768;

/** Mirrors `MIN_ZOOM_LEVEL` / `MAX_ZOOM_LEVEL` in the app's theme constants. */
const PHONE_ZOOM_MIN = 60;
const PHONE_ZOOM_MAX = 130;
const PHONE_ZOOM_STEP = 10;
const PHONE_ZOOM_DEFAULT = 100;
const PHONE_ZOOM_STORAGE_KEY = 'vrcx0-phone-ui-scale';

type MobileTab = 'feed' | 'friends' | 'notification' | 'settings' | 'more';
type PhoneThemeMode = Extract<ThemeMode, 'system' | 'light' | 'dark'>;

/**
 * Routes reachable from the "more" sheet, in the order the desktop rail lists
 * them. `labelKey` must exist in `src/localization/*.json` — the shell has no
 * strings of its own except the two below.
 */
const MORE_ROUTES: Array<{ path: string; labelKey: string }> = [
    { path: '/friends-locations', labelKey: 'nav_tooltip.friends_locations' },
    { path: '/search', labelKey: 'nav_tooltip.search' },
    { path: '/browse-history', labelKey: 'browse_history.title' },
    { path: '/favorites/friends', labelKey: 'nav_tooltip.favorite_friends' },
    { path: '/favorites/groups', labelKey: 'saved_group_favorites.title' },
    { path: '/favorites/worlds', labelKey: 'nav_tooltip.favorite_worlds' },
    { path: '/favorites/avatars', labelKey: 'nav_tooltip.favorite_avatars' },
    { path: '/social/friend-log', labelKey: 'nav_tooltip.friend_log' },
    { path: '/social/friend-list', labelKey: 'nav_tooltip.friend_list' },
    { path: '/social/moderation', labelKey: 'nav_tooltip.moderation' },
    { path: '/my-avatars', labelKey: 'nav_tooltip.my_avatars' },
    { path: '/activity', labelKey: 'view.activity.title' },
    { path: '/charts/mutual', labelKey: 'view.charts.mutual_friend.tab_label' },
    { path: '/tools', labelKey: 'nav_tooltip.tools' },
    { path: '/themes', labelKey: 'view.community_themes.search_placeholder' }
];

/**
 * The two labels with no upstream key: "more" and the tab bar's accessible
 * name. Everything else comes from the app's own locale files.
 */
const OWN_LABELS: Record<string, { more: string; navigation: string }> = {
    en: { more: 'More', navigation: 'Navigation' },
    'zh-CN': { more: '更多', navigation: '导航' },
    'zh-TW': { more: '更多', navigation: '導覽' },
    ja: { more: 'その他', navigation: 'ナビゲーション' },
    ko: { more: '더 보기', navigation: '탐색' },
    de: { more: 'Mehr', navigation: 'Navigation' },
    fr: { more: 'Plus', navigation: 'Navigation' },
    es: { more: 'Más', navigation: 'Navegación' },
    pt: { more: 'Mais', navigation: 'Navegação' },
    ru: { more: 'Ещё', navigation: 'Навигация' },
    cs: { more: 'Více', navigation: 'Navigace' }
};

function ownLabels(language: string | undefined) {
    const candidate = (language ?? '').trim().replace(/_/g, '-');
    const direct = OWN_LABELS[candidate];
    if (direct) {
        return direct;
    }
    const base = candidate.split('-')[0]?.toLowerCase() ?? '';
    const match = Object.keys(OWN_LABELS).find(
        (code) => code.toLowerCase() === base
    );
    return (match ? OWN_LABELS[match] : undefined) ?? OWN_LABELS['en'];
}

/**
 * The phone's own interface scale, as a percentage.
 *
 * The desktop zoom drives the webview's zoom factor, which a browser tab does
 * not have — `tauriClient.webview.setZoom` is a no-op behind the shim. So the
 * phone shell keeps its own value in this browser and applies it by scaling the
 * root font size: Tailwind's spacing and text sizes are all `rem`-based, so
 * every element shrinks or grows together instead of only the text.
 */
function readPhoneZoom(): number {
    try {
        const stored = Number(
            window.localStorage.getItem(PHONE_ZOOM_STORAGE_KEY)
        );
        if (Number.isFinite(stored) && stored >= PHONE_ZOOM_MIN) {
            return Math.min(PHONE_ZOOM_MAX, Math.round(stored));
        }
    } catch {
        // Private windows may refuse storage; the default is fine.
    }
    return PHONE_ZOOM_DEFAULT;
}

function clampPhoneZoom(value: number): number {
    return Math.min(
        PHONE_ZOOM_MAX,
        Math.max(
            PHONE_ZOOM_MIN,
            Math.round(value / PHONE_ZOOM_STEP) * PHONE_ZOOM_STEP
        )
    );
}

function usePhoneZoom(): [number, (next: number) => void] {
    const [zoom, setZoom] = useState(readPhoneZoom);

    useEffect(() => {
        document.documentElement.style.fontSize = `${zoom}%`;
        try {
            window.localStorage.setItem(PHONE_ZOOM_STORAGE_KEY, String(zoom));
        } catch {
            // Nothing to persist when storage is unavailable.
        }
        return () => {
            document.documentElement.style.removeProperty('font-size');
        };
    }, [zoom]);

    return [zoom, (next: number) => setZoom(clampPhoneZoom(next))];
}

/** The three theme choices the phone sheet offers. */
const PHONE_THEME_MODES: Array<{ mode: PhoneThemeMode; labelKey: string }> = [
    {
        mode: 'system',
        labelKey: 'view.settings.appearance.appearance.theme_mode_system'
    },
    {
        mode: 'light',
        labelKey: 'view.settings.appearance.appearance.theme_mode_light'
    },
    {
        mode: 'dark',
        labelKey: 'view.settings.appearance.appearance.theme_mode_dark'
    }
];

function PhoneThemeIcon({ mode }: { mode: PhoneThemeMode }) {
    if (mode === 'light') {
        return <SunIcon className="size-4" />;
    }
    if (mode === 'dark') {
        return <MoonIcon className="size-4" />;
    }
    return <MonitorIcon className="size-4" />;
}

/** Which tab a pathname belongs to; the friends tab has no route of its own. */
function tabForPath(pathname: string): MobileTab {
    if (pathname.startsWith('/notification')) {
        return 'notification';
    }
    if (pathname.startsWith('/settings')) {
        return 'settings';
    }
    if (MORE_ROUTES.some((route) => pathname.startsWith(route.path))) {
        return 'more';
    }
    return 'feed';
}

/**
 * Whether the phone shell should render.
 *
 * `useIsMobile` exists in `src/`, but this shell has to decide before the
 * desktop shell mounts — rendering one and swapping would drop the routed
 * page's state on every rotation.
 */
function usePhoneViewport(): boolean {
    const [isPhone, setIsPhone] = useState(() =>
        typeof window === 'undefined'
            ? false
            : window.innerWidth < MOBILE_BREAKPOINT
    );

    useEffect(() => {
        const query = window.matchMedia(
            `(max-width: ${MOBILE_BREAKPOINT - 1}px)`
        );
        const onChange = () => {
            setIsPhone(window.innerWidth < MOBILE_BREAKPOINT);
        };
        query.addEventListener('change', onChange);
        onChange();
        return () => query.removeEventListener('change', onChange);
    }, []);

    return isPhone;
}

/**
 * Phone-only layout overrides for pages that are shared with the desktop shell.
 *
 * `AppTitleBar` is rendered by `AppRouterContent` — a sibling of this shell, not
 * a descendant — and the routed pages render inside it, so neither can be
 * styled from a React prop here. The seam is a style rule plus a flag on
 * `<html>`, which also keeps every selector scoped: a desktop tab that merely
 * happens to be narrow is unaffected.
 *
 * The feed needs no structural change: both the table (`FeedTableShell`) and
 * the virtual list (`FeedVirtualListShell`) size their columns from the
 * `--vrcx-0-col-<id>` custom properties, including the `min-width` that forces
 * horizontal scrolling. Those properties are written as inline styles on the
 * table / list root, so the override has to target that element and use
 * `!important` — an ancestor rule would lose to the inline declaration.
 */
function usePhoneStyles(enabled: boolean) {
    useEffect(() => {
        const root = document.documentElement;
        // `dataset.vrcx0Phone` would produce `data-vrcx0-phone`; the attribute
        // is spelled out so it matches the selectors below.
        const attribute = 'data-vrcx-0-phone';
        if (!enabled) {
            root.removeAttribute(attribute);
            return undefined;
        }
        root.setAttribute(attribute, 'true');

        const style = document.createElement('style');
        style.textContent = `
            [data-vrcx-0-phone="true"] [data-vrcx-0-surface="titlebar"] {
                display: none !important;
            }

            /* Settings: the category rail is a fixed 176px column beside the
               content, which leaves the content unreadable at 390px. Stack them
               and let the rail scroll sideways instead. */
            [data-vrcx-0-phone="true"] [data-vrcx-0-settings-layout] {
                flex-direction: column !important;
                gap: 0.5rem !important;
            }
            [data-vrcx-0-phone="true"] [data-vrcx-0-settings-layout] > [data-slot="tabs-list"] {
                width: 100% !important;
                flex-direction: row !important;
                overflow-x: auto !important;
                overscroll-behavior-x: contain;
                scrollbar-width: none;
            }
            [data-vrcx-0-phone="true"] [data-vrcx-0-settings-layout] > [data-slot="tabs-list"]::-webkit-scrollbar {
                display: none;
            }
            [data-vrcx-0-phone="true"] [data-vrcx-0-settings-layout] > [data-slot="tabs-list"] > [data-slot="tabs-tab"] {
                width: auto !important;
                flex: 0 0 auto !important;
                padding-inline: 0.75rem !important;
            }

            /* Feed columns. Desktop widths total ~616px, so the list scrolls
               sideways at 390px and the type column's icon is clipped. These
               come to ~300px, which leaves room for the stretch column even on
               a 360px phone. */
            [data-vrcx-0-phone="true"] [data-vrcx-0-surface="data-table"] table,
            [data-vrcx-0-phone="true"] [data-column-sizing-root] {
                --vrcx-0-col-expander: 1.75rem !important;
                --vrcx-0-col-created_at: 2.75rem !important;
                --vrcx-0-col-displayName: 6rem !important;
                --vrcx-0-col-type: 5.5rem !important;
                --vrcx-0-col-detail: 4rem !important;
                --vrcx-0-table-cell-padding-inline: 0.375rem !important;
            }
        `;
        document.head.append(style);
        return () => {
            style.remove();
            root.removeAttribute(attribute);
        };
    }, [enabled]);
}

function MobileTabButton({
    active,
    badge,
    icon,
    label,
    onClick
}: {
    active: boolean;
    badge?: number;
    icon: React.ReactNode;
    label: string;
    onClick: () => void;
}) {
    return (
        <button
            type="button"
            aria-label={label}
            aria-current={active ? 'page' : undefined}
            onClick={onClick}
            className={cn(
                'relative flex min-w-0 flex-1 flex-col items-center justify-center gap-0.5 py-1.5 text-[11px] leading-tight transition-colors',
                active
                    ? 'text-foreground'
                    : 'text-muted-foreground hover:text-foreground'
            )}
        >
            <span className="relative flex size-5 items-center justify-center">
                {icon}
                {badge && badge > 0 ? (
                    <span className="bg-destructive text-destructive-foreground absolute -top-1 -right-2 flex h-3.5 min-w-3.5 items-center justify-center rounded-full px-1 text-[9px] leading-none font-medium">
                        {badge > 99 ? '99+' : badge}
                    </span>
                ) : null}
            </span>
            <span className="max-w-full truncate">{label}</span>
            {active ? (
                <span
                    aria-hidden="true"
                    className="bg-foreground absolute top-0 h-0.5 w-8 rounded-full"
                />
            ) : null}
        </button>
    );
}

function MoreSheet({
    open,
    title,
    onClose
}: {
    open: boolean;
    title: string;
    onClose: () => void;
}) {
    const { t } = useTranslation();
    const navigate = useNavigate();
    const location = useLocation();
    const themeMode = useShellStore((state) => state.themeMode);
    const [zoom, setZoom] = usePhoneZoom();

    if (!open) {
        return null;
    }

    function chooseThemeMode(mode: PhoneThemeMode) {
        // Persisted through the app's own setter so the desktop shell and the
        // settings page agree with what the phone picked.
        void setThemeModePreference(mode).catch((error: unknown) => {
            console.warn('Failed to change the theme mode:', error);
        });
    }

    return (
        <div
            className="fixed inset-0 z-50 flex flex-col justify-end"
            role="dialog"
            aria-modal="true"
        >
            <button
                type="button"
                aria-label={t('common.actions.close')}
                className="absolute inset-0 bg-black/50"
                onClick={onClose}
            />
            <div className="bg-background relative z-10 flex max-h-[80vh] flex-col rounded-t-xl pb-[env(safe-area-inset-bottom)]">
                <div className="flex shrink-0 items-center justify-between border-b px-4 py-3">
                    <span className="text-sm font-medium">{title}</span>
                    <button
                        type="button"
                        className="text-muted-foreground hover:text-foreground text-sm"
                        onClick={onClose}
                    >
                        {t('common.actions.close')}
                    </button>
                </div>
                <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain">
                    {/* Interface scale: the desktop zoom control is stripped
                        from the web build, and a phone needs it most. */}
                    <div className="border-b px-4 py-3">
                        <div className="mb-2 flex items-center justify-between">
                            <span className="text-sm">
                                {t('view.settings.appearance.appearance.zoom')}
                            </span>
                            <span className="text-muted-foreground text-xs tabular-nums">
                                {zoom}%
                            </span>
                        </div>
                        <div className="flex items-center gap-2">
                            <button
                                type="button"
                                aria-label={t('app_menu.zoom_out')}
                                disabled={zoom <= PHONE_ZOOM_MIN}
                                onClick={() => setZoom(zoom - PHONE_ZOOM_STEP)}
                                className="border-border hover:bg-accent flex size-9 items-center justify-center rounded-md border disabled:opacity-40"
                            >
                                <MinusIcon className="size-4" />
                            </button>
                            <button
                                type="button"
                                onClick={() => setZoom(PHONE_ZOOM_DEFAULT)}
                                className="border-border hover:bg-accent flex h-9 min-w-0 flex-1 items-center justify-center rounded-md border text-xs"
                            >
                                {t('app_menu.reset_zoom')}
                            </button>
                            <button
                                type="button"
                                aria-label={t('app_menu.zoom_in')}
                                disabled={zoom >= PHONE_ZOOM_MAX}
                                onClick={() => setZoom(zoom + PHONE_ZOOM_STEP)}
                                className="border-border hover:bg-accent flex size-9 items-center justify-center rounded-md border disabled:opacity-40"
                            >
                                <PlusIcon className="size-4" />
                            </button>
                        </div>
                    </div>

                    {/* Day / night. "System" follows the phone's own setting,
                        which `startThemeModeSync` already listens to. */}
                    <div className="border-b px-4 py-3">
                        <span className="mb-2 block text-sm">
                            {t(
                                'view.settings.appearance.appearance.theme_mode'
                            )}
                        </span>
                        <div className="grid grid-cols-3 gap-2">
                            {PHONE_THEME_MODES.map((entry) => (
                                <button
                                    key={entry.mode}
                                    type="button"
                                    aria-pressed={themeMode === entry.mode}
                                    onClick={() => chooseThemeMode(entry.mode)}
                                    className={cn(
                                        'border-border flex h-9 items-center justify-center gap-1.5 rounded-md border text-xs transition-colors',
                                        themeMode === entry.mode
                                            ? 'bg-accent text-accent-foreground'
                                            : 'hover:bg-accent/50'
                                    )}
                                >
                                    <PhoneThemeIcon mode={entry.mode} />
                                    <span className="truncate">
                                        {t(entry.labelKey)}
                                    </span>
                                </button>
                            ))}
                        </div>
                    </div>

                    <div className="px-2 py-2">
                        {MORE_ROUTES.map((route) => (
                            <button
                                key={route.path}
                                type="button"
                                onClick={() => {
                                    navigate(route.path);
                                    onClose();
                                }}
                                className={cn(
                                    'flex w-full items-center rounded-md px-3 py-2.5 text-left text-sm transition-colors',
                                    location.pathname.startsWith(route.path)
                                        ? 'bg-accent text-accent-foreground'
                                        : 'hover:bg-accent/50'
                                )}
                            >
                                {t(route.labelKey)}
                            </button>
                        ))}
                    </div>
                </div>
            </div>
        </div>
    );
}

/**
 * The phone shell. `AppShellRoute` renders this instead of `AppShellLayout`
 * below 768px.
 */
export function MobileShellLayout() {
    const { t, i18n } = useTranslation();
    const navigate = useNavigate();
    const location = useLocation();
    const unseenCount = useVrcNotificationStore((state) => state.unseenCount);
    const [friendsOpen, setFriendsOpen] = useState(false);
    const [moreOpen, setMoreOpen] = useState(false);
    const labels = ownLabels(i18n.resolvedLanguage ?? i18n.language);

    // The shell is only ever rendered on a phone; `ResponsiveShellLayout`
    // owns the styles, this only keeps them alive while it is mounted.
    usePhoneStyles(true);

    const activeTab = useMemo(
        () => tabForPath(location.pathname),
        [location.pathname]
    );

    // The friends tab is a sheet over the current page rather than a route, so
    // it has to close when the user navigates somewhere else.
    useEffect(() => {
        setFriendsOpen(false);
        setMoreOpen(false);
    }, [location.pathname]);

    return (
        <div
            data-vrcx-0-surface="mobile-shell"
            className="flex h-full min-h-0 w-full flex-col overflow-hidden"
        >
            <div className="min-h-0 min-w-0 flex-1 overflow-hidden">
                {friendsOpen ? (
                    <SidePanel className="h-full w-full" />
                ) : (
                    <Outlet />
                )}
            </div>

            <nav
                aria-label={labels.navigation}
                className="bg-background/95 supports-backdrop-filter:bg-background/80 shrink-0 border-t pb-[env(safe-area-inset-bottom)] backdrop-blur"
            >
                <div className="flex items-stretch">
                    <MobileTabButton
                        active={activeTab === 'feed' && !friendsOpen}
                        label={t('nav_tooltip.feed')}
                        icon={<RssIcon className="size-5" />}
                        onClick={() => {
                            setFriendsOpen(false);
                            navigate('/feed');
                        }}
                    />
                    <MobileTabButton
                        active={friendsOpen}
                        label={t('side_panel.friends')}
                        icon={<UsersIcon className="size-5" />}
                        onClick={() => setFriendsOpen((open) => !open)}
                    />
                    <MobileTabButton
                        active={activeTab === 'notification' && !friendsOpen}
                        badge={unseenCount}
                        label={t('nav_tooltip.notification')}
                        icon={<BellIcon className="size-5" />}
                        onClick={() => {
                            setFriendsOpen(false);
                            navigate('/notification');
                        }}
                    />
                    <MobileTabButton
                        active={activeTab === 'settings' && !friendsOpen}
                        label={t('nav_tooltip.settings')}
                        icon={<SettingsIcon className="size-5" />}
                        onClick={() => {
                            setFriendsOpen(false);
                            navigate('/settings');
                        }}
                    />
                    <MobileTabButton
                        active={activeTab === 'more' || moreOpen}
                        label={labels.more}
                        icon={<MoreHorizontalIcon className="size-5" />}
                        onClick={() => setMoreOpen((open) => !open)}
                    />
                </div>
            </nav>

            <MoreSheet
                open={moreOpen}
                title={labels.more}
                onClose={() => setMoreOpen(false)}
            />
        </div>
    );
}

/**
 * Chooses the shell for the current viewport.
 *
 * Rendered in place of `AppShellLayout` by `AppShellRoute`, so the desktop
 * shell is never mounted on a phone and never unmounted on a desktop.
 */
export function ResponsiveShellLayout({
    DesktopShell
}: {
    DesktopShell: React.ComponentType;
}) {
    const isPhone = usePhoneViewport();
    usePhoneStyles(isPhone);
    return isPhone ? <MobileShellLayout /> : <DesktopShell />;
}
