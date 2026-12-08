/**
 * Translations for the web-only surfaces (token prompt, access-token card).
 *
 * These strings live outside `src/`, so they cannot go through the upstream
 * locale JSON files — `src/` stays byte-identical to upstream. The tables below
 * are keyed by the same language codes the app uses
 * (`src/localization/languageCodes.json`), and anything missing falls back to
 * English.
 */
import { useTranslation } from 'react-i18next';

export interface WebStrings {
    cardTitle: string;
    cardDescription: string;
    currentLabel: string;
    currentDescription: string;
    notSet: string;
    newLabel: string;
    newDescription: string;
    save: string;
    checking: string;
    clear: string;
    saved: string;
    notPersisted: string;
    cleared: string;
    rejected: string;
    unreachable: string;
    invalidChars: string;
    hostAuthLabel: string;
    hostAuthRequired: string;
    hostAuthOpen: string;
    hostAuthDescription: string;
    overlayTitle: string;
    overlayHint: string;
    unlock: string;
    aboutTagline: string;
    aboutUpstreamVersion: string;
    aboutDescription: string;
    aboutLinksTitle: string;
    aboutWebRepository: string;
    aboutUpstreamRepository: string;
    aboutIssues: string;
    aboutSupportUpstream: string;
}

const en: WebStrings = {
    cardTitle: 'Web access token',
    cardDescription: 'Shared secret the web host requires for every API call.',
    currentLabel: 'Current token',
    currentDescription: 'Stored in this browser only.',
    notSet: 'Not set',
    newLabel: 'New token',
    newDescription: 'Checked against the host before it is stored.',
    save: 'Save',
    checking: 'Checking…',
    clear: 'Clear',
    saved: 'Token saved. Reload the page to reconnect with it.',
    notPersisted:
        'Token changed, but the host has no token file to save it to, so a restart reverts it. Start the host with VRCX0_WEB_TOKEN_FILE to keep rotations.',
    cleared: 'Token cleared. The next request asks for a new one.',
    rejected: 'The server rejected that token.',
    unreachable: 'The server could not be reached.',
    invalidChars: 'A token cannot contain line breaks or control characters.',
    hostAuthLabel: 'Host authentication',
    hostAuthRequired: 'Token required',
    hostAuthOpen: 'Open (no token)',
    hostAuthDescription:
        'Start the host with an empty VRCX0_WEB_TOKEN (or VRCX0_WEB_NO_TOKEN=1) to let anyone who can reach this port in without a token.',
    overlayTitle: 'VRCX-0 web host',
    overlayHint: 'Paste the access token printed by the server on startup.',
    unlock: 'Unlock',
    aboutTagline: 'Self-hosted web host for VRCX-0.',
    aboutUpstreamVersion: 'based on VRCX-0 {version}',
    aboutDescription:
        'A community fork of the upstream VRCX-0 project (GPL-3.0), served by your own host. Not affiliated with VRChat Inc.',
    aboutLinksTitle: 'Links',
    aboutWebRepository: 'Web project',
    aboutUpstreamRepository: 'Upstream VRCX-0',
    aboutIssues: 'Report an issue',
    aboutSupportUpstream: 'Sponsor upstream'
};

const STRINGS: Record<string, WebStrings> = {
    en,
    'zh-CN': {
        cardTitle: '网页访问令牌',
        cardDescription: '网页宿主每次 API 调用都要求的共享密钥。',
        currentLabel: '当前令牌',
        currentDescription: '仅保存在此浏览器中。',
        notSet: '未设置',
        newLabel: '新令牌',
        newDescription: '保存前会先向宿主验证。',
        save: '保存',
        checking: '验证中…',
        clear: '清除',
        saved: '令牌已保存。刷新页面以使用新令牌重新连接。',
        notPersisted:
            '令牌已更换，但宿主没有令牌文件可保存，重启后会恢复原值。请用 VRCX0_WEB_TOKEN_FILE 启动宿主，轮换才能长期生效。',
        cleared: '令牌已清除。下次请求会要求重新输入。',
        rejected: '服务器拒绝了该令牌。',
        unreachable: '无法连接到服务器。',
        invalidChars: '令牌不能包含换行或控制字符。',
        hostAuthLabel: '宿主鉴权',
        hostAuthRequired: '需要令牌',
        hostAuthOpen: '开放（无需令牌）',
        hostAuthDescription:
            '以空的 VRCX0_WEB_TOKEN（或 VRCX0_WEB_NO_TOKEN=1）启动宿主，即可让能访问此端口的任何人直接进入。',
        overlayTitle: 'VRCX-0 网页宿主',
        overlayHint: '粘贴服务器启动时打印的访问令牌。',
        unlock: '解锁',
        aboutTagline: '自托管的 VRCX-0 网页宿主。',
        aboutUpstreamVersion: '基于 VRCX-0 {version}',
        aboutDescription:
            '基于上游 VRCX-0 项目（GPL-3.0）的社区分支，由你自己的宿主提供，与 VRChat Inc. 无隶属关系。',
        aboutLinksTitle: '链接',
        aboutWebRepository: '网页版项目',
        aboutUpstreamRepository: '上游 VRCX-0',
        aboutIssues: '反馈问题',
        aboutSupportUpstream: '赞助上游'
    },
    'zh-TW': {
        cardTitle: '網頁存取權杖',
        cardDescription: '網頁宿主每次 API 呼叫都要求的共用密鑰。',
        currentLabel: '目前權杖',
        currentDescription: '僅儲存在此瀏覽器中。',
        notSet: '未設定',
        newLabel: '新權杖',
        newDescription: '儲存前會先向宿主驗證。',
        save: '儲存',
        checking: '驗證中…',
        clear: '清除',
        saved: '權杖已儲存。重新整理頁面以使用新權杖重新連線。',
        notPersisted:
            '權杖已更換，但宿主沒有權杖檔案可儲存，重新啟動後會恢復原值。請用 VRCX0_WEB_TOKEN_FILE 啟動宿主，輪換才能長期生效。',
        cleared: '權杖已清除。下次請求會要求重新輸入。',
        rejected: '伺服器拒絕了該權杖。',
        unreachable: '無法連線到伺服器。',
        invalidChars: '權杖不能包含換行或控制字元。',
        hostAuthLabel: '宿主驗證',
        hostAuthRequired: '需要權杖',
        hostAuthOpen: '開放（無需權杖）',
        hostAuthDescription:
            '以空的 VRCX0_WEB_TOKEN（或 VRCX0_WEB_NO_TOKEN=1）啟動宿主，即可讓能存取此連接埠的任何人直接進入。',
        overlayTitle: 'VRCX-0 網頁宿主',
        overlayHint: '貼上伺服器啟動時印出的存取權杖。',
        unlock: '解鎖',
        aboutTagline: '自架的 VRCX-0 網頁宿主。',
        aboutUpstreamVersion: '基於 VRCX-0 {version}',
        aboutDescription:
            '基於上游 VRCX-0 專案（GPL-3.0）的社群分支，由你自己的宿主提供，與 VRChat Inc. 無隸屬關係。',
        aboutLinksTitle: '連結',
        aboutWebRepository: '網頁版專案',
        aboutUpstreamRepository: '上游 VRCX-0',
        aboutIssues: '回報問題',
        aboutSupportUpstream: '贊助上游'
    },
    ja: {
        cardTitle: 'ウェブアクセストークン',
        cardDescription:
            'ウェブホストがすべての API 呼び出しに要求する共有シークレットです。',
        currentLabel: '現在のトークン',
        currentDescription: 'このブラウザーにのみ保存されます。',
        notSet: '未設定',
        newLabel: '新しいトークン',
        newDescription: '保存前にホストで検証します。',
        save: '保存',
        checking: '確認中…',
        clear: '消去',
        saved: 'トークンを保存しました。ページを再読み込みすると新しいトークンで再接続します。',
        notPersisted:
            'トークンを変更しましたが、ホストに保存先のファイルがないため、再起動すると元に戻ります。VRCX0_WEB_TOKEN_FILE でホストを起動すると変更が保持されます。',
        cleared:
            'トークンを消去しました。次回のリクエストで再入力を求められます。',
        rejected: 'サーバーがそのトークンを拒否しました。',
        unreachable: 'サーバーに接続できません。',
        invalidChars: 'トークンに改行や制御文字を含めることはできません。',
        hostAuthLabel: 'ホスト認証',
        hostAuthRequired: 'トークンが必要',
        hostAuthOpen: 'オープン（トークン不要）',
        hostAuthDescription:
            'VRCX0_WEB_TOKEN を空にする（または VRCX0_WEB_NO_TOKEN=1）と、このポートに到達できる人は誰でもトークンなしで入れます。',
        overlayTitle: 'VRCX-0 ウェブホスト',
        overlayHint:
            'サーバーの起動時に表示されたアクセストークンを貼り付けてください。',
        unlock: 'ロック解除',
        aboutTagline: 'セルフホスト型の VRCX-0 ウェブホスト。',
        aboutUpstreamVersion: 'VRCX-0 {version} ベース',
        aboutDescription:
            '上流の VRCX-0 プロジェクト（GPL-3.0）のコミュニティフォークで、自分のホストが配信します。VRChat Inc. とは関係ありません。',
        aboutLinksTitle: 'リンク',
        aboutWebRepository: 'ウェブ版プロジェクト',
        aboutUpstreamRepository: '上流の VRCX-0',
        aboutIssues: '問題を報告',
        aboutSupportUpstream: '上流をスポンサー'
    },
    ko: {
        cardTitle: '웹 액세스 토큰',
        cardDescription:
            '웹 호스트가 모든 API 호출에 요구하는 공유 비밀입니다.',
        currentLabel: '현재 토큰',
        currentDescription: '이 브라우저에만 저장됩니다.',
        notSet: '설정 안 됨',
        newLabel: '새 토큰',
        newDescription: '저장하기 전에 호스트에서 확인합니다.',
        save: '저장',
        checking: '확인 중…',
        clear: '지우기',
        saved: '토큰을 저장했습니다. 페이지를 새로 고쳐 새 토큰으로 다시 연결하세요.',
        notPersisted:
            '토큰을 변경했지만 호스트에 저장할 토큰 파일이 없어 다시 시작하면 원래대로 돌아갑니다. VRCX0_WEB_TOKEN_FILE로 호스트를 시작하면 변경이 유지됩니다.',
        cleared: '토큰을 지웠습니다. 다음 요청에서 다시 입력해야 합니다.',
        rejected: '서버가 해당 토큰을 거부했습니다.',
        unreachable: '서버에 연결할 수 없습니다.',
        invalidChars: '토큰에는 줄바꿈이나 제어 문자를 넣을 수 없습니다.',
        hostAuthLabel: '호스트 인증',
        hostAuthRequired: '토큰 필요',
        hostAuthOpen: '열림(토큰 없음)',
        hostAuthDescription:
            'VRCX0_WEB_TOKEN을 비우거나 VRCX0_WEB_NO_TOKEN=1로 호스트를 시작하면 이 포트에 접근할 수 있는 누구나 토큰 없이 들어올 수 있습니다.',
        overlayTitle: 'VRCX-0 웹 호스트',
        overlayHint: '서버가 시작할 때 출력한 액세스 토큰을 붙여넣으세요.',
        unlock: '잠금 해제',
        aboutTagline: '자체 호스팅 VRCX-0 웹 호스트.',
        aboutUpstreamVersion: 'VRCX-0 {version} 기반',
        aboutDescription:
            '업스트림 VRCX-0 프로젝트(GPL-3.0)의 커뮤니티 포크이며, 직접 호스팅합니다. VRChat Inc.와는 관련이 없습니다.',
        aboutLinksTitle: '링크',
        aboutWebRepository: '웹 프로젝트',
        aboutUpstreamRepository: '업스트림 VRCX-0',
        aboutIssues: '문제 신고',
        aboutSupportUpstream: '업스트림 후원'
    },
    de: {
        cardTitle: 'Web-Zugriffstoken',
        cardDescription:
            'Gemeinsames Geheimnis, das der Web-Host für jeden API-Aufruf verlangt.',
        currentLabel: 'Aktuelles Token',
        currentDescription: 'Wird nur in diesem Browser gespeichert.',
        notSet: 'Nicht festgelegt',
        newLabel: 'Neues Token',
        newDescription: 'Wird vor dem Speichern gegen den Host geprüft.',
        save: 'Speichern',
        checking: 'Wird geprüft…',
        clear: 'Löschen',
        saved: 'Token gespeichert. Lade die Seite neu, um dich damit zu verbinden.',
        notPersisted:
            'Token geändert, aber der Host hat keine Tokendatei zum Speichern, daher wird es beim Neustart zurückgesetzt. Starte den Host mit VRCX0_WEB_TOKEN_FILE, damit Änderungen erhalten bleiben.',
        cleared: 'Token gelöscht. Die nächste Anfrage fragt erneut danach.',
        rejected: 'Der Server hat dieses Token abgelehnt.',
        unreachable: 'Der Server ist nicht erreichbar.',
        invalidChars:
            'Ein Token darf keine Zeilenumbrüche oder Steuerzeichen enthalten.',
        hostAuthLabel: 'Host-Authentifizierung',
        hostAuthRequired: 'Token erforderlich',
        hostAuthOpen: 'Offen (kein Token)',
        hostAuthDescription:
            'Starte den Host mit leerem VRCX0_WEB_TOKEN (oder VRCX0_WEB_NO_TOKEN=1), damit jeder, der diesen Port erreicht, ohne Token hereinkommt.',
        overlayTitle: 'VRCX-0 Web-Host',
        overlayHint:
            'Füge das Zugriffstoken ein, das der Server beim Start ausgibt.',
        unlock: 'Entsperren',
        aboutTagline: 'Selbst gehosteter Web-Host für VRCX-0.',
        aboutUpstreamVersion: 'basierend auf VRCX-0 {version}',
        aboutDescription:
            'Ein Community-Fork des Upstream-Projekts VRCX-0 (GPL-3.0), ausgeliefert von deinem eigenen Host. Nicht mit VRChat Inc. verbunden.',
        aboutLinksTitle: 'Links',
        aboutWebRepository: 'Web-Projekt',
        aboutUpstreamRepository: 'Upstream VRCX-0',
        aboutIssues: 'Problem melden',
        aboutSupportUpstream: 'Upstream unterstützen'
    },
    fr: {
        cardTitle: 'Jeton d’accès web',
        cardDescription:
            'Secret partagé que l’hôte web exige pour chaque appel d’API.',
        currentLabel: 'Jeton actuel',
        currentDescription: 'Stocké uniquement dans ce navigateur.',
        notSet: 'Non défini',
        newLabel: 'Nouveau jeton',
        newDescription: 'Vérifié auprès de l’hôte avant d’être enregistré.',
        save: 'Enregistrer',
        checking: 'Vérification…',
        clear: 'Effacer',
        saved: 'Jeton enregistré. Recharge la page pour te reconnecter avec.',
        notPersisted:
            'Jeton modifié, mais l’hôte n’a pas de fichier de jeton où l’enregistrer : un redémarrage rétablira l’ancien. Démarre l’hôte avec VRCX0_WEB_TOKEN_FILE pour conserver les rotations.',
        cleared: 'Jeton effacé. La prochaine requête en redemandera un.',
        rejected: 'Le serveur a refusé ce jeton.',
        unreachable: 'Le serveur est injoignable.',
        invalidChars:
            'Un jeton ne peut pas contenir de saut de ligne ni de caractère de contrôle.',
        hostAuthLabel: 'Authentification de l’hôte',
        hostAuthRequired: 'Jeton requis',
        hostAuthOpen: 'Ouvert (sans jeton)',
        hostAuthDescription:
            'Démarre l’hôte avec un VRCX0_WEB_TOKEN vide (ou VRCX0_WEB_NO_TOKEN=1) pour que quiconque atteint ce port entre sans jeton.',
        overlayTitle: 'Hôte web VRCX-0',
        overlayHint:
            'Colle le jeton d’accès affiché par le serveur au démarrage.',
        unlock: 'Déverrouiller',
        aboutTagline: 'Hôte web auto-hébergé pour VRCX-0.',
        aboutUpstreamVersion: 'basé sur VRCX-0 {version}',
        aboutDescription:
            'Un fork communautaire du projet amont VRCX-0 (GPL-3.0), servi par ton propre hôte. Sans lien avec VRChat Inc.',
        aboutLinksTitle: 'Liens',
        aboutWebRepository: 'Projet web',
        aboutUpstreamRepository: 'VRCX-0 amont',
        aboutIssues: 'Signaler un problème',
        aboutSupportUpstream: 'Soutenir l’amont'
    },
    es: {
        cardTitle: 'Token de acceso web',
        cardDescription:
            'Secreto compartido que el host web exige en cada llamada a la API.',
        currentLabel: 'Token actual',
        currentDescription: 'Se guarda solo en este navegador.',
        notSet: 'Sin definir',
        newLabel: 'Nuevo token',
        newDescription: 'Se comprueba con el host antes de guardarlo.',
        save: 'Guardar',
        checking: 'Comprobando…',
        clear: 'Borrar',
        saved: 'Token guardado. Recarga la página para reconectar con él.',
        notPersisted:
            'Token cambiado, pero el host no tiene un archivo de token donde guardarlo, así que un reinicio lo revertirá. Inicia el host con VRCX0_WEB_TOKEN_FILE para conservar los cambios.',
        cleared: 'Token borrado. La próxima petición pedirá uno nuevo.',
        rejected: 'El servidor rechazó ese token.',
        unreachable: 'No se pudo conectar con el servidor.',
        invalidChars:
            'Un token no puede contener saltos de línea ni caracteres de control.',
        hostAuthLabel: 'Autenticación del host',
        hostAuthRequired: 'Se requiere token',
        hostAuthOpen: 'Abierto (sin token)',
        hostAuthDescription:
            'Inicia el host con VRCX0_WEB_TOKEN vacío (o VRCX0_WEB_NO_TOKEN=1) para que cualquiera que alcance este puerto entre sin token.',
        overlayTitle: 'Host web VRCX-0',
        overlayHint:
            'Pega el token de acceso que el servidor muestra al arrancar.',
        unlock: 'Desbloquear',
        aboutTagline: 'Host web autoalojado para VRCX-0.',
        aboutUpstreamVersion: 'basado en VRCX-0 {version}',
        aboutDescription:
            'Un fork comunitario del proyecto original VRCX-0 (GPL-3.0), servido por tu propio host. Sin relación con VRChat Inc.',
        aboutLinksTitle: 'Enlaces',
        aboutWebRepository: 'Proyecto web',
        aboutUpstreamRepository: 'VRCX-0 original',
        aboutIssues: 'Informar de un problema',
        aboutSupportUpstream: 'Apoyar al original'
    },
    pt: {
        cardTitle: 'Token de acesso web',
        cardDescription:
            'Segredo partilhado que o host web exige em cada chamada de API.',
        currentLabel: 'Token atual',
        currentDescription: 'Guardado apenas neste navegador.',
        notSet: 'Não definido',
        newLabel: 'Novo token',
        newDescription: 'Verificado junto do host antes de ser guardado.',
        save: 'Guardar',
        checking: 'A verificar…',
        clear: 'Limpar',
        saved: 'Token guardado. Recarrega a página para voltar a ligar com ele.',
        notPersisted:
            'Token alterado, mas o host não tem um ficheiro de token onde o guardar, por isso um reinício reverte-o. Inicia o host com VRCX0_WEB_TOKEN_FILE para manter as rotações.',
        cleared: 'Token limpo. O próximo pedido voltará a pedir um.',
        rejected: 'O servidor rejeitou esse token.',
        unreachable: 'Não foi possível contactar o servidor.',
        invalidChars:
            'Um token não pode conter quebras de linha nem caracteres de controlo.',
        hostAuthLabel: 'Autenticação do host',
        hostAuthRequired: 'Token obrigatório',
        hostAuthOpen: 'Aberto (sem token)',
        hostAuthDescription:
            'Inicia o host com VRCX0_WEB_TOKEN vazio (ou VRCX0_WEB_NO_TOKEN=1) para que qualquer pessoa que alcance esta porta entre sem token.',
        overlayTitle: 'Host web VRCX-0',
        overlayHint:
            'Cola o token de acesso que o servidor mostra ao arrancar.',
        unlock: 'Desbloquear',
        aboutTagline: 'Host web auto-hospedado para o VRCX-0.',
        aboutUpstreamVersion: 'baseado no VRCX-0 {version}',
        aboutDescription:
            'Um fork comunitário do projeto original VRCX-0 (GPL-3.0), servido pelo teu próprio host. Sem relação com a VRChat Inc.',
        aboutLinksTitle: 'Ligações',
        aboutWebRepository: 'Projeto web',
        aboutUpstreamRepository: 'VRCX-0 original',
        aboutIssues: 'Reportar um problema',
        aboutSupportUpstream: 'Apoiar o original'
    },
    ru: {
        cardTitle: 'Токен доступа к веб-версии',
        cardDescription:
            'Общий секрет, который веб-хост требует при каждом вызове API.',
        currentLabel: 'Текущий токен',
        currentDescription: 'Хранится только в этом браузере.',
        notSet: 'Не задан',
        newLabel: 'Новый токен',
        newDescription: 'Проверяется на хосте перед сохранением.',
        save: 'Сохранить',
        checking: 'Проверка…',
        clear: 'Очистить',
        saved: 'Токен сохранён. Перезагрузите страницу, чтобы подключиться с ним.',
        notPersisted:
            'Токен изменён, но у хоста нет файла токенов для его сохранения, поэтому после перезапуска он вернётся. Запустите хост с VRCX0_WEB_TOKEN_FILE, чтобы изменения сохранялись.',
        cleared: 'Токен очищен. При следующем запросе будет запрошен новый.',
        rejected: 'Сервер отклонил этот токен.',
        unreachable: 'Не удалось связаться с сервером.',
        invalidChars:
            'Токен не может содержать переводов строк и управляющих символов.',
        hostAuthLabel: 'Аутентификация хоста',
        hostAuthRequired: 'Требуется токен',
        hostAuthOpen: 'Открыт (без токена)',
        hostAuthDescription:
            'Запустите хост с пустым VRCX0_WEB_TOKEN (или VRCX0_WEB_NO_TOKEN=1), чтобы любой, кто может обратиться к этому порту, входил без токена.',
        overlayTitle: 'Веб-хост VRCX-0',
        overlayHint:
            'Вставьте токен доступа, который сервер выводит при запуске.',
        unlock: 'Разблокировать',
        aboutTagline: 'Веб-хост VRCX-0 для самостоятельного размещения.',
        aboutUpstreamVersion: 'на основе VRCX-0 {version}',
        aboutDescription:
            'Общественный форк исходного проекта VRCX-0 (GPL-3.0), работающий на вашем собственном хосте. Не связан с VRChat Inc.',
        aboutLinksTitle: 'Ссылки',
        aboutWebRepository: 'Веб-проект',
        aboutUpstreamRepository: 'Исходный VRCX-0',
        aboutIssues: 'Сообщить о проблеме',
        aboutSupportUpstream: 'Поддержать исходный проект'
    },
    cs: {
        cardTitle: 'Přístupový token webu',
        cardDescription:
            'Sdílený tajný klíč, který webový hostitel vyžaduje při každém volání API.',
        currentLabel: 'Současný token',
        currentDescription: 'Uložen pouze v tomto prohlížeči.',
        notSet: 'Nenastaveno',
        newLabel: 'Nový token',
        newDescription: 'Před uložením se ověří u hostitele.',
        save: 'Uložit',
        checking: 'Ověřování…',
        clear: 'Vymazat',
        saved: 'Token uložen. Obnovte stránku, abyste se s ním připojili.',
        notPersisted:
            'Token byl změněn, ale hostitel nemá soubor s tokenem, kam by jej uložil, takže se po restartu vrátí. Spusťte hostitele s VRCX0_WEB_TOKEN_FILE, aby se změny zachovaly.',
        cleared: 'Token vymazán. Při dalším požadavku budete vyzváni znovu.',
        rejected: 'Server tento token odmítl.',
        unreachable: 'Server je nedostupný.',
        invalidChars: 'Token nesmí obsahovat zalomení řádku ani řídicí znaky.',
        hostAuthLabel: 'Ověření hostitele',
        hostAuthRequired: 'Vyžadován token',
        hostAuthOpen: 'Otevřeno (bez tokenu)',
        hostAuthDescription:
            'Spusťte hostitele s prázdným VRCX0_WEB_TOKEN (nebo VRCX0_WEB_NO_TOKEN=1), aby se kdokoli, kdo dosáhne na tento port, dostal dovnitř bez tokenu.',
        overlayTitle: 'Webový hostitel VRCX-0',
        overlayHint:
            'Vložte přístupový token, který server vypíše při spuštění.',
        unlock: 'Odemknout',
        aboutTagline: 'Webový hostitel VRCX-0 pro vlastní nasazení.',
        aboutUpstreamVersion: 'založeno na VRCX-0 {version}',
        aboutDescription:
            'Komunitní fork původního projektu VRCX-0 (GPL-3.0), provozovaný na vašem vlastním hostiteli. Bez vazby na VRChat Inc.',
        aboutLinksTitle: 'Odkazy',
        aboutWebRepository: 'Webový projekt',
        aboutUpstreamRepository: 'Původní VRCX-0',
        aboutIssues: 'Nahlásit problém',
        aboutSupportUpstream: 'Podpořit původní projekt'
    }
};

/**
 * Strings for `language`, falling back to English for anything unknown.
 *
 * Kept local instead of importing `normalizeLanguageCode` from `src/` so
 * `tsconfig.web.json` stays scoped to `web-shims/`: `zh-Hant`/`zh-TW`/`zh-HK`
 * resolve to traditional Chinese, every other `zh-*` to simplified, and the rest
 * match on their base language.
 */
export function webStrings(language: string | null | undefined): WebStrings {
    const candidate = language?.trim().replace(/_/g, '-') ?? '';
    if (!candidate) {
        return en;
    }
    const direct = STRINGS[candidate];
    if (direct) {
        return direct;
    }
    const parts = candidate.split('-').filter(Boolean);
    const base = parts[0]?.toLowerCase() ?? '';
    if (!base) {
        return en;
    }
    if (base === 'zh') {
        const detail = parts.slice(1).map((part) => part.toLowerCase());
        const traditional =
            detail.includes('hant') ||
            detail.some((part) => ['tw', 'hk', 'mo'].includes(part));
        return traditional ? STRINGS['zh-TW'] : STRINGS['zh-CN'];
    }
    const match = Object.keys(STRINGS).find(
        (code) => code.toLowerCase() === base
    );
    return (match ? STRINGS[match] : undefined) ?? en;
}

/** Reactive variant: re-renders when the interface language changes. */
export function useWebStrings(): WebStrings {
    const { i18n } = useTranslation();
    return webStrings(i18n.resolvedLanguage ?? i18n.language);
}
