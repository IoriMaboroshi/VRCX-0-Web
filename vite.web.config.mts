import fs from 'node:fs';
import { resolve } from 'node:path';

import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import browserslist from 'browserslist';
import { browserslistToTargets } from 'lightningcss';
import { defineConfig, type Alias, type Plugin } from 'vite';

/**
 * Web build of the VRCX-0 frontend.
 *
 * `src/` is shared verbatim with the desktop build: the only thing that makes
 * it run in a browser is the alias table below, which points the five
 * `@tauri-apps/*` seams at browser shims under `web-shims/`.
 */
const shims = (file: string) => resolve(import.meta.dirname, 'web-shims', file);

/**
 * Exact regexes, not string keys: Vite's string aliases also match on a
 * `/`-boundary prefix, and `@tauri-apps/api/webview` must not swallow
 * `@tauri-apps/api/webviewWindow`.
 */
const tauriAliases: Alias[] = [
    { find: /^@tauri-apps\/api\/core$/, replacement: shims('core.ts') },
    { find: /^@tauri-apps\/api\/event$/, replacement: shims('event.ts') },
    { find: /^@tauri-apps\/api\/window$/, replacement: shims('window.ts') },
    {
        find: /^@tauri-apps\/api\/webviewWindow$/,
        replacement: shims('webviewWindow.ts')
    },
    { find: /^@tauri-apps\/api\/webview$/, replacement: shims('webview.ts') },
    { find: /^@tauri-apps\/api\/dpi$/, replacement: shims('window.ts') },
    { find: /^@tauri-apps\/plugin-fs$/, replacement: shims('plugin-fs.ts') }
];

const browserTargets =
    'last 2 Chrome versions, last 2 Edge versions, last 2 Firefox versions, last 2 Safari versions';

/**
 * Desktop and local-game-client UI that has no meaning behind a browser tab,
 * stripped at build time so `src/` stays byte-identical to upstream.
 *
 * Each entry is a regex against one source file. A pattern that stops matching
 * (upstream changed the markup) fails the build instead of silently shipping
 * dead controls again.
 */
interface ChromeRewrite {
    file: string;
    patterns: Array<[RegExp, string]>;
}

const REMOVED_WEB_SETTING_CARDS = [
    'system.startup',
    'system.window',
    'system.vrchat',
    'system.updates',
    'integrations.discord',
    'notifications.desktop',
    'notifications.desktop_widget',
    'notifications.tts',
    'notifications.test',
    'advanced.import-recovery'
];

const REMOVED_WEB_SETTING_IDS = [
    'notifications.in-app.taskbar-dot',
    'notifications.dnd.end-on-game-start',
    'advanced.storage.data-location',
    'advanced.storage.auto-sweep-cache',
    'advanced.storage.gamelog',
    'advanced.troubleshooting.udon-exception-logging',
    'advanced.troubleshooting.resource-load-logging',
    'advanced.troubleshooting.deep-link-registration'
];

const chromeRewrites: ChromeRewrite[] = [
    {
        // Phone shell: below 768px the three-column desktop shell is unusable,
        // so `AppShellRoute` picks the web build's single-column shell instead.
        file: '/src/app/router.tsx',
        patterns: [
            [
                /import \{ protectedRoutes, publicRoutes, RouteLoadingFallback \} from '\.\/routes';/,
                "import { protectedRoutes, publicRoutes, RouteLoadingFallback } from './routes';\nimport { ResponsiveShellLayout } from '../../web-shims/MobileLayout';"
            ],
            [
                /<AppShellLayout \/>/,
                '<ResponsiveShellLayout DesktopShell={AppShellLayout} />'
            ]
        ]
    },
    {
        // Minimize / maximize / close: the browser owns the window.
        file: '/src/components/layout/AppTitleBar.tsx',
        patterns: [
            [
                /[ \t]*<div className="flex h-full shrink-0 items-center pl-2">[\s\S]*?\n[ \t]*<\/div>\n/,
                ''
            ]
        ]
    },
    {
        // Strip game-client / desktop-only status-bar segments and toggles.
        file: '/src/components/layout/status-bar/StatusBarFooter.tsx',
        patterns: [
            [
                /const sessionActions = \(\n[ \t]*<>\n[ \t]*<ChatboxToggle \/>\n[ \t]*<DoNotDisturbMenu \/>\n[ \t]*<GameIsolationToggle \/>\n[ \t]*<BackgroundModeButton \/>\n[ \t]*<\/>\n[ \t]*\);/,
                'const sessionActions = <DoNotDisturbMenu />;'
            ],
            [
                /<DesktopWidgetToggle \/>\n[ \t]*\{sessionActions\}/,
                '{sessionActions}'
            ],
            [
                /\n[ \t]*\{visibility\.vrchat \? <VrchatSegment \/> : null\}\n[ \t]*\{visibility\.steamvr \? <SteamVrSegment \/> : null\}\n[ \t]*\{visibility\.instanceQueue \? \(\n[ \t]*<InstanceQueueSegment \/>\n[ \t]*\) : null\}\n[ \t]*\{visibility\.nowPlaying \? <NowPlayingSegment \/> : null\}/,
                ''
            ],
            [/\n[ \t]*<DataDirMigrationSegment \/>/, ''],
            [
                /\n[ \t]*<DesktopWidgetToggle \/>\n[ \t]*<OfflineRecordIndicator \/>/,
                ''
            ],
            // Interface zoom drives the desktop webview zoom factor.
            [/\n[ \t]*\{visibility\.zoom \? <ZoomSegment \/> : null\}/, '']
        ]
    },
    {
        // ...and the context-menu checkboxes for removed status-bar segments.
        file: '/src/components/layout/status-bar/StatusBarContextMenuContent.tsx',
        patterns: [
            [/\n[ \t]*\['vrchat', 'status_bar\.game'\],/, ''],
            [/\n[ \t]*\['steamvr', 'SteamVR'\],/, ''],
            [/\n[ \t]*\['instanceQueue', 'status_bar\.instance_queue'\],/, ''],
            [/\n[ \t]*\['zoom', 'status_bar\.zoom'\],/, ''],
            [/,?\n[ \t]*\['nowPlaying', 'status_bar\.now_playing'\]/, '']
        ]
    },
    {
        // Sidebar window mode shrinks the desktop window to a friends-only
        // strip; a browser tab has no window to shrink.
        file: '/src/components/layout/useTitleBarActions.tsx',
        patterns: [
            [/\n[ \t]*UnfoldHorizontalIcon\n/, '\n'],
            [/\n[ \t]*FoldHorizontalIcon,\n/, '\n'],
            [
                /import \{ useCriticalTaskStore \} from '@\/state\/criticalTaskStore';\n/,
                ''
            ],
            [
                /import \{\n[ \t]*enterSidebarWindowMode,\n[ \t]*restoreNormalWindowMode,\n[ \t]*runAfterRestoringNormalWindow,\n[ \t]*setWindowAlwaysOnTop\n[ \t]*\} from '@\/services\/windowModeService';/,
                "import {\n    runAfterRestoringNormalWindow,\n    setWindowAlwaysOnTop\n} from '@/services/windowModeService';"
            ],
            [
                /[ \t]*const criticalTaskActive = useCriticalTaskStore\(\n[ \t]*\(state\) => state\.activeTasks\.length > 0\n[ \t]*\);\n/,
                ''
            ],
            [
                /[ \t]*const sidebarWindowModeBlocked = [^\n]*\n[ \t]*const sidebarWindowModeLabel = [\s\S]*?\}, \[sidebarWindowMode, sidebarWindowModeBlocked\]\);\n\n/,
                ''
            ],
            [
                /[ \t]*const SidebarWindowModeIcon = [\s\S]*?\n[ \t]*\);\n/,
                '    const sidebarWindowModeButton = null;\n'
            ]
        ]
    },
    {
        // Application menu: "switch to background mode" hides the desktop
        // window and keeps the process alive, which a browser tab cannot do;
        // "restart" and "quit" drive the desktop process, which a tab has none of.
        file: '/src/components/layout/AppMenuBar.tsx',
        patterns: [
            [
                /import \{ startBackgroundModeForCurrentSession \} from '@\/services\/backgroundModeService';\n/,
                ''
            ],
            [
                /import \{\n[ \t]*exitApplication,\n[ \t]*restartApplication\n[ \t]*\} from '@\/services\/shellIntegrationService';\n/,
                ''
            ],
            [
                /[ \t]*async function runStartBackgroundMode\(\) \{[\s\S]*?\n[ \t]*\}\n\n/,
                ''
            ],
            [
                /[ \t]*async function runRestartApplication\(\) \{[\s\S]*?\n[ \t]*\}\n\n/,
                ''
            ],
            [
                /[ \t]*<MenuItem\n[ \t]*onClick=\{\(\) => \{\n[ \t]*runStartBackgroundMode\(\);\n[ \t]*\}\}\n[ \t]*>\n[ \t]*\{t\('app_menu\.start_background_mode'\)\}\n[ \t]*<\/MenuItem>\n/,
                ''
            ],
            [
                /[ \t]*<MenuItem\n[ \t]*onClick=\{\(\) => \{\n[ \t]*runRestartApplication\(\);\n[ \t]*\}\}\n[ \t]*>\n[ \t]*\{t\('app_menu\.restart'\)\}\n[ \t]*<\/MenuItem>\n/,
                ''
            ],
            [
                /[ \t]*<MenuItem\n[ \t]*onClick=\{\(\) => \{\n[ \t]*exitApplication\(\);\n[ \t]*\}\}\n[ \t]*>\n[ \t]*\{t\('app_menu\.quit'\)\}\n[ \t]*<\/MenuItem>\n/,
                ''
            ]
        ]
    },
    {
        // Same for the macOS native-menu action host (dead on a web host, but
        // it is the same background-mode / restart / quit feature).
        file: '/src/components/layout/MacNativeMenuActionHost.tsx',
        patterns: [
            [
                /import \{ startBackgroundModeForCurrentSession \} from '@\/services\/backgroundModeService';\n/,
                ''
            ],
            [
                /import \{\n[ \t]*exitApplication,\n[ \t]*restartApplication\n[ \t]*\} from '@\/services\/shellIntegrationService';\n/,
                ''
            ],
            [
                /[ \t]*const runStartBackgroundMode = useCallback\(async \(\) => \{[\s\S]*?\}, \[t\]\);\n\n/,
                ''
            ],
            [
                /[ \t]*const runRestartApplication = useCallback\(async \(\) => \{[\s\S]*?\}, \[t\]\);\n\n/,
                ''
            ],
            [
                /[ \t]*case 'start-background-mode':\n[ \t]*runStartBackgroundMode\(\);\n[ \t]*break;\n/,
                ''
            ],
            [
                /[ \t]*case 'restart':\n[ \t]*runRestartApplication\(\);\n[ \t]*break;\n/,
                ''
            ],
            [
                /[ \t]*case 'quit':\n[ \t]*exitApplication\(\);\n[ \t]*break;\n/,
                ''
            ],
            [/[ \t]*runStartBackgroundMode,\n/, ''],
            [/[ \t]*runRestartApplication,\n/, '']
        ]
    },
    {
        // Sidebar nav entries that depend on local VRChat game logs / process.
        file: '/src/shared/constants/ui.ts',
        patterns: [
            [
                /[ \t]*\{\n[ \t]*key: 'game-log',[\s\S]*?routeName: 'player-list'\n[ \t]*\},\n/,
                ''
            ]
        ]
    },
    {
        // Default sidebar layout entries for game-log / instance-history / player-list.
        file: '/src/components/layout/navMenuModel.ts',
        patterns: [
            [
                /[ \t]*\{ type: 'item', key: 'game-log' \},\n[ \t]*\{ type: 'item', key: 'instance-history' \},\n[ \t]*\{ type: 'item', key: 'player-list' \},\n/,
                ''
            ]
        ]
    },
    {
        // Protected routes for removed game-client / local-file pages.
        file: '/src/app/routes.tsx',
        patterns: [
            [
                /[ \t]*\{\n[ \t]*path: '\/game-log',[\s\S]*?'PlayerListPage'\n[ \t]*\)\n[ \t]*\},\n/,
                ''
            ],
            [
                /[ \t]*\{\n[ \t]*path: '\/tools\/screenshot-metadata',[\s\S]*?'ChatboxPage'\n[ \t]*\)\n[ \t]*\},\n/,
                ''
            ]
        ]
    },
    {
        // Tools page: remove local-file/process tools & empty categories, and
        // allow VRChat server Gallery without local screenshotCache capability.
        file: '/src/shared/constants/tools.ts',
        patterns: [
            [
                /[ \t]*\{ key: 'shortcuts', labelKey: 'view\.tools\.shortcuts\.header' \},\n/,
                ''
            ],
            [
                /[ \t]*\{ key: 'vrchat', labelKey: 'view\.tools\.category\.vrchat' \},\n/,
                ''
            ],
            [
                /[ \t]*\{ key: 'debug', labelKey: 'view\.tools\.category\.debug' \},\n/,
                ''
            ],
            [
                /[ \t]*\{\n[ \t]*key: 'screenshot-metadata',[\s\S]*?routeName: 'screenshot-metadata' \}\n[ \t]*\},\n/,
                ''
            ],
            [
                /(\n[ \t]*key: 'gallery',[\s\S]*?navEligible: true,)\n[ \t]*requiredCapability: 'screenshotCache',/,
                '$1'
            ],
            [
                /[ \t]*\{\n[ \t]*key: 'vrc-photos',[\s\S]*?routeName: 'vrchat-log' \}\n[ \t]*\},\n/,
                ''
            ],
            [
                /[ \t]*\{\n[ \t]*key: 'offline-record',[\s\S]*?dialogKey: 'offline-record' \}\n[ \t]*\},\n/,
                ''
            ],
            [
                /[ \t]*\{\n[ \t]*key: 'crash-dumps',[\s\S]*?method: 'showRegistryBackupDialog'\n[ \t]*\}\n[ \t]*\},\n/,
                ''
            ]
        ]
    },
    {
        // Dialog instance-history tabs rely on local game-log database rows.
        file: '/src/components/dialogs/group-dialog/groupDialogFilters.ts',
        patterns: [
            [
                /[ \t]*\{\n[ \t]*value: 'instance-history',\n[ \t]*label: t\('dialog\.previous_instances\.header'\)\n[ \t]*\},\n/,
                ''
            ]
        ]
    },
    {
        file: '/src/components/dialogs/user-dialog/userDialogViewData.ts',
        patterns: [
            [
                /[ \t]*\{\n[ \t]*value: 'instance-history',\n[ \t]*label: translate\('dialog\.previous_instances\.header'\),\n[ \t]*hidden: !isCurrentUser\n[ \t]*\},\n/,
                ''
            ]
        ]
    },
    {
        // Settings: drop VR and Media tabs, and mark the layout so the web
        // build's phone shell can stack the category rail above the content.
        file: '/src/features/settings/SettingsPage.tsx',
        patterns: [
            [
                /[ \t]*<MemoSettingsVrTab \/>\n[ \t]*<MemoSettingsMediaTab \/>\n/,
                ''
            ],
            [
                /[ \t]*<Tabs\n[ \t]*orientation="vertical"\n/,
                '            <Tabs\n                data-vrcx-0-settings-layout="true"\n                orientation="vertical"\n'
            ]
        ]
    },
    {
        // Settings manifest: drop VR & Media tabs and filter removed cards/entries
        // out of settings search and deep links.
        file: '/src/shared/constants/settingsManifest.ts',
        patterns: [
            [
                /[ \t]*\['vr', 'view\.settings\.category\.vr'\],\n[ \t]*\['media', 'view\.settings\.category\.media'\],\n/,
                ''
            ],
            [
                /export const SETTINGS_CARDS: readonly SettingsCardDefinition\[\] = cards;\nexport const SETTINGS_MANIFEST: readonly SettingsManifestEntry\[\] = entries;/,
                `const WEB_REMOVED_TABS = new Set<string>(['vr', 'media']);
const WEB_REMOVED_CARDS = new Set<string>(${JSON.stringify(REMOVED_WEB_SETTING_CARDS)});
const WEB_REMOVED_SETTINGS = new Set<string>(${JSON.stringify(REMOVED_WEB_SETTING_IDS)});
export const SETTINGS_CARDS: readonly SettingsCardDefinition[] = cards.filter(
    (card) => !WEB_REMOVED_TABS.has(card.tab) && !WEB_REMOVED_CARDS.has(card.id)
);
export const SETTINGS_MANIFEST: readonly SettingsManifestEntry[] = entries.filter(
    (entry) =>
        !WEB_REMOVED_TABS.has(entry.tab) &&
        !WEB_REMOVED_CARDS.has(entry.cardId) &&
        !WEB_REMOVED_SETTINGS.has(entry.id)
);`
            ]
        ]
    },
    {
        // Settings -> System: remove startup, window/tray, VRChat process & updater cards.
        file: '/src/features/settings/components/settings-tabs/SettingsSystemTab.tsx',
        patterns: [
            [
                /[ \t]*<SettingsCard\n[ \t]*cardId="system\.startup"[\s\S]*?<SettingsCard\n[ \t]*cardId="system\.network"/,
                '            <SettingsCard\n                cardId="system.network"'
            ],
            // Add the web host's access token card below the network card.
            [
                /import \{ useSettingsSystemTabState \} from '\.\.\/useSettingsSystemTabState';/,
                "import { useSettingsSystemTabState } from '../useSettingsSystemTabState';\nimport { WebAccessTokenCard } from '../../../../../web-shims/WebAccessTokenCard';"
            ],
            [
                /(\n[ \t]*)<\/SettingsCard>\n[ \t]*<\/SettingsTabContent>/,
                '$1</SettingsCard>$1<WebAccessTokenCard />$1</SettingsTabContent>'
            ]
        ]
    },
    {
        // Settings -> Integrations: remove desktop Discord Rich Presence card.
        file: '/src/features/settings/components/settings-tabs/SettingsIntegrationsTab.tsx',
        patterns: [
            [
                /[ \t]*<SettingsCard\n[ \t]*cardId="integrations\.discord"[\s\S]*?<SettingsCard\n[ \t]*cardId="integrations\.translation"/,
                '            <SettingsCard\n                cardId="integrations.translation"'
            ]
        ]
    },
    {
        // Settings -> Notifications: remove taskbar dot, end-on-game-start, and
        // desktop toast / desktop widget / native TTS / test notification cards.
        file: '/src/features/settings/components/settings-tabs/SettingsNotificationsInAppCard.tsx',
        patterns: [
            [
                /[ \t]*\{showTaskbarIconDot \? \(\n[ \t]*<Field\n[ \t]*settingId="notifications\.in-app\.taskbar-dot"[\s\S]*?<\/Field>\n[ \t]*\) : null\}\n/,
                ''
            ]
        ]
    },
    {
        file: '/src/features/settings/components/settings-tabs/SettingsNotificationsTab.tsx',
        patterns: [
            [
                /[ \t]*<Field\n[ \t]*settingId="notifications\.dnd\.end-on-game-start"[\s\S]*?<Field\n[ \t]*settingId="notifications\.dnd\.busy-status"/,
                '                <Field\n                    settingId="notifications.dnd.busy-status"'
            ],
            [
                /[ \t]*<SettingsCard\n[ \t]*cardId="notifications\.desktop"[\s\S]*?\{webhookSettings\}\n[ \t]*<SettingsCard\n[ \t]*cardId="notifications\.test"[\s\S]*?<\/SettingsCard>/,
                '            {webhookSettings}'
            ]
        ]
    },
    {
        // Settings -> Advanced: remove local data dir picker, VRChat client cache sweep,
        // game-log toggle, and legacy VRCX / local game-log import card.
        file: '/src/features/settings/components/settings-tabs/SettingsAdvancedTab.tsx',
        patterns: [
            [
                /[ \t]*<Field\n[ \t]*settingId="advanced\.storage\.data-location"[\s\S]*?<Field\n[ \t]*settingId="advanced\.storage\.avatar-cleanup"/,
                '                <Field\n                    settingId="advanced.storage.avatar-cleanup"'
            ],
            [
                /[ \t]*\{gameLogPersistenceSupported \? \(\n[ \t]*<Field\n[ \t]*settingId="advanced\.storage\.gamelog"[\s\S]*?<\/Field>\n[ \t]*\) : null\}\n/,
                ''
            ],
            [
                /[ \t]*<SettingsCard\n[ \t]*cardId="advanced\.import-recovery"[\s\S]*?<\/SettingsCard>\n/,
                ''
            ]
        ]
    },
    {
        // Settings -> Advanced -> Troubleshooting: remove Udon / resource game-log
        // switches and desktop OS deep-link registration.
        file: '/src/features/settings/components/settings-tabs/AdvancedTroubleshootingGroup.tsx',
        patterns: [
            [
                /[ \t]*<SettingsSectionHeading[\s\S]*?<DeepLinkRegistrationField \/>\n/,
                ''
            ]
        ]
    },
    {
        // About: the upstream dialog shows the desktop release, a contributors
        // wall fed by a command the web host does not serve (so it always renders
        // the "failed to load" line) and the desktop sponsor block. Replace the
        // whole module with the web host's own dialog, which keeps the same
        // export name for `AppMenuBar` and `MacNativeMenuActionHost`.
        file: '/src/components/about/AboutDialog.tsx',
        patterns: [
            [
                /^[\s\S]*$/,
                "export { AboutVrcxDialog } from '../../../web-shims/AboutDialog';\n"
            ]
        ]
    }
];

/**
 * Browser tab icons, taken from the desktop app icon so the web host looks
 * like the same product. `index.html` is shared with the desktop build and
 * carries no `<link rel="icon">`, and `copyPublicDir` is off, so the tags and
 * the files are both produced here.
 */
const faviconSources: Array<{ name: string; source: string }> = [
    { name: 'favicon.ico', source: 'src-tauri/icons/icon.ico' },
    { name: 'favicon-32x32.png', source: 'src-tauri/icons/32x32.png' },
    { name: 'apple-touch-icon.png', source: 'src-tauri/icons/128x128.png' }
];

function webFaviconPlugin(): Plugin {
    return {
        name: 'vrcx-0-web-favicon',
        apply: 'build',
        generateBundle() {
            for (const { name, source } of faviconSources) {
                const file = resolve(import.meta.dirname, source);
                if (!fs.existsSync(file)) {
                    throw new Error(`missing favicon source: ${source}`);
                }
                this.emitFile({
                    type: 'asset',
                    fileName: name,
                    source: fs.readFileSync(file)
                });
            }
        },
        transformIndexHtml: {
            order: 'post',
            handler(html) {
                const tags = [
                    '<link rel="icon" href="/favicon.ico" sizes="48x48" />',
                    '<link rel="icon" type="image/png" href="/favicon-32x32.png" sizes="32x32" />',
                    '<link rel="apple-touch-icon" href="/apple-touch-icon.png" />'
                ].join('\n        ');
                const marker = '<title>VRCX-0</title>';
                if (!html.includes(marker)) {
                    throw new Error(
                        `web favicon injection no longer matches index.html: ${marker}`
                    );
                }
                return html.replace(marker, `${marker}\n        ${tags}`);
            }
        }
    };
}

function webChromePlugin(): Plugin {
    return {
        name: 'vrcx-0-web-chrome',
        enforce: 'pre',
        transform(code, id) {
            const file = id.split('?')[0].replaceAll('\\', '/');
            const rewrite = chromeRewrites.find((entry) =>
                file.endsWith(entry.file)
            );
            if (!rewrite) {
                return null;
            }
            let next = code;
            for (const [pattern, replacement] of rewrite.patterns) {
                if (!pattern.test(next)) {
                    throw new Error(
                        `web chrome rewrite no longer matches ${rewrite.file}: ${pattern}`
                    );
                }
                next = next.replace(pattern, replacement);
            }
            return { code: next, map: null };
        }
    };
}

export default defineConfig(() => {
    const tauriConf = JSON.parse(
        fs.readFileSync(
            new URL('./src-tauri/tauri.conf.json', import.meta.url),
            'utf-8'
        )
    );
    const version = tauriConf.version;
    // The web host's own version lives in its Cargo manifest, which is the
    // single source of truth: the release workflow bumps nothing else.
    const hostManifest = fs.readFileSync(
        new URL('./crates/host-web/Cargo.toml', import.meta.url),
        'utf-8'
    );
    const hostVersion = /^version\s*=\s*"([^"]+)"/m.exec(hostManifest)?.[1];
    if (!hostVersion) {
        throw new Error(
            'could not read the version from crates/host-web/Cargo.toml'
        );
    }
    const backend = process.env['VRCX0_WEB_BACKEND'] || 'http://127.0.0.1:8790';

    return {
        base: '/',
        plugins: [
            webChromePlugin(),
            webFaviconPlugin(),
            react(),
            tailwindcss()
        ],
        resolve: {
            alias: [
                {
                    find: /^@\//,
                    replacement: `${resolve(import.meta.dirname, 'src')}/`
                },
                ...tauriAliases
            ]
        },
        css: {
            transformer: 'lightningcss' as const,
            lightningcss: {
                targets: browserslistToTargets(browserslist(browserTargets))
            }
        },
        define: {
            // Stays the upstream version: `parseReleaseVersion` rejects a
            // `0.x` version, and `VERSION` also decides which release channel
            // the changelog and the database upgrade gate look at.
            VERSION: JSON.stringify(version),
            VRCX_0_BUILD_LABEL: JSON.stringify('web'),
            // Shown next to the Help menu, so the web build is identifiable
            // even though `VERSION` reports the upstream release.
            VRCX_0_BUILD_BADGE: JSON.stringify(`Web ${hostVersion}`),
            // There is no desktop updater behind a browser tab.
            VRCX_0_DISABLE_UPDATE_CHECK: JSON.stringify(true),
            VRCX_0_MACOS_SYSTEM_FONTS_ENABLED: JSON.stringify(false)
        },
        server: {
            port: 9001,
            strictPort: true,
            proxy: {
                // `/api/events` is a WebSocket, so the proxy must upgrade it.
                '/api': { target: backend, changeOrigin: true, ws: true },
                '/media': { target: backend, changeOrigin: true }
            }
        },
        build: {
            target: 'es2022',
            outDir: 'dist-web',
            emptyOutDir: true,
            copyPublicDir: false,
            reportCompressedSize: false,
            chunkSizeWarningLimit: 700,
            assetsInlineLimit: 0,
            // Raw licence metadata for everything bundled into the browser
            // build. `scripts/generate-web-licenses.ts` turns it into the
            // manifest the in-app third-party notices dialog fetches.
            license: {
                fileName: 'licenses/frontend-licenses.json'
            }
        }
    };
});
