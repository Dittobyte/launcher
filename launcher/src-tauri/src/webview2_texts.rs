// SPDX-License-Identifier: GPL-3.0-or-later
//! What webview2.rs says while there is no page to say it: in the language of Windows, because the launcher's own language is kept by
//! the page. The same languages as src/i18n.

pub struct Texts {
    /// {size}: the download in MB; {space}: the free space it needs in GB
    pub ask: &'static str,
    pub downloading: &'static str,
    pub unpacking: &'static str,
    pub no_space: &'static str,
    pub failed: &'static str,
    pub own_failed: &'static str,
    pub open_page: &'static str,
    pub crashed: &'static str,
}

/// The texts for a Windows language id (its low ten bits are the language).
pub fn for_language(id: u16) -> &'static Texts {
    match id & 0x3ff {
        0x04 if matches!(id, 0x0404 | 0x0c04 | 0x1404 | 0x7c04) => &ZH_TW,
        0x04 => &ZH_CN,
        0x07 => &DE,
        0x0a => &ES,
        0x0c => &FR,
        0x10 => &IT,
        0x11 => &JA,
        0x12 => &KO,
        0x16 => &PT_BR,
        0x21 => &ID,
        _ => &EN,
    }
}

#[cfg(windows)]
pub fn texts() -> &'static Texts {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    // SAFETY: takes nothing, returns a number.
    for_language(unsafe { GetUserDefaultUILanguage() })
}

const EN: Texts = Texts {
    ask: "The launcher cannot open because WebView2, the part of Windows that shows its pages, is missing or damaged on this PC. Your games and saves are not affected.\n\nDownload a separate copy from Microsoft, only for this launcher? The download is {size} MB and needs {space} GB of free space.",
    downloading: "Downloading WebView2 from Microsoft...",
    unpacking: "Unpacking WebView2...",
    no_space: "There is not enough free space on this drive.",
    failed: "WebView2 could not be set up for the launcher.",
    own_failed: "The launcher's own copy of WebView2 does not work either.",
    open_page: "Open Microsoft's WebView2 page? Install or repair WebView2 there, then open the launcher again.",
    crashed: "The launcher had to close because of an error. Please attach this log file when you report it.",
};

const DE: Texts = Texts {
    ask: "Der Launcher kann nicht geöffnet werden, weil WebView2, der Teil von Windows, der seine Seiten anzeigt, auf diesem PC fehlt oder beschädigt ist. Deine Spiele und Spielstände sind nicht betroffen.\n\nEine eigene Kopie von Microsoft herunterladen, nur für diesen Launcher? Der Download ist {size} MB groß und braucht {space} GB freien Speicherplatz.",
    downloading: "WebView2 wird von Microsoft heruntergeladen...",
    unpacking: "WebView2 wird entpackt...",
    no_space: "Auf diesem Laufwerk ist nicht genug Speicherplatz frei.",
    failed: "WebView2 konnte für den Launcher nicht eingerichtet werden.",
    own_failed: "Auch die eigene WebView2-Kopie des Launchers funktioniert nicht.",
    open_page: "Microsofts WebView2-Seite öffnen? Installiere oder repariere WebView2 dort und öffne den Launcher dann erneut.",
    crashed: "Der Launcher musste wegen eines Fehlers geschlossen werden. Bitte hänge diese Protokolldatei an, wenn du ihn meldest.",
};

const ES: Texts = Texts {
    ask: "El launcher no puede abrirse porque WebView2, la parte de Windows que muestra sus páginas, falta o está dañado en este PC. Tus juegos y partidas no se ven afectados.\n\n¿Descargar una copia aparte de Microsoft, solo para este launcher? La descarga es de {size} MB y necesita {space} GB libres.",
    downloading: "Descargando WebView2 de Microsoft...",
    unpacking: "Descomprimiendo WebView2...",
    no_space: "No hay suficiente espacio libre en esta unidad.",
    failed: "No se pudo preparar WebView2 para el launcher.",
    own_failed: "La copia de WebView2 del launcher tampoco funciona.",
    open_page: "¿Abrir la página de WebView2 de Microsoft? Instala o repara WebView2 allí y vuelve a abrir el launcher.",
    crashed: "El launcher tuvo que cerrarse por un error. Adjunta este archivo de registro cuando lo comuniques.",
};

const FR: Texts = Texts {
    ask: "Le launcher ne peut pas s'ouvrir car WebView2, la partie de Windows qui affiche ses pages, est absent ou endommagé sur ce PC. Vos jeux et sauvegardes ne sont pas touchés.\n\nTélécharger une copie séparée depuis Microsoft, uniquement pour ce launcher ? Le téléchargement fait {size} Mo et demande {space} Go d'espace libre.",
    downloading: "Téléchargement de WebView2 depuis Microsoft...",
    unpacking: "Extraction de WebView2...",
    no_space: "Il n'y a pas assez d'espace libre sur ce disque.",
    failed: "WebView2 n'a pas pu être installé pour le launcher.",
    own_failed: "La copie de WebView2 du launcher ne fonctionne pas non plus.",
    open_page: "Ouvrir la page WebView2 de Microsoft ? Installez ou réparez-y WebView2, puis rouvrez le launcher.",
    crashed: "Le launcher a dû se fermer à cause d'une erreur. Joignez ce fichier journal quand vous la signalez.",
};

const ID: Texts = Texts {
    ask: "Launcher tidak bisa dibuka karena WebView2, bagian Windows yang menampilkan halamannya, tidak ada atau rusak di PC ini. Game dan data simpanan Anda tidak terpengaruh.\n\nUnduh salinan terpisah dari Microsoft, hanya untuk launcher ini? Unduhannya {size} MB dan memerlukan ruang kosong {space} GB.",
    downloading: "Mengunduh WebView2 dari Microsoft...",
    unpacking: "Mengekstrak WebView2...",
    no_space: "Ruang kosong di drive ini tidak cukup.",
    failed: "WebView2 tidak dapat disiapkan untuk launcher.",
    own_failed: "Salinan WebView2 milik launcher juga tidak berfungsi.",
    open_page: "Buka halaman WebView2 Microsoft? Instal atau perbaiki WebView2 di sana, lalu buka lagi launcher.",
    crashed: "Launcher harus ditutup karena terjadi kesalahan. Lampirkan berkas log ini saat Anda melaporkannya.",
};

const IT: Texts = Texts {
    ask: "Il launcher non può aprirsi perché WebView2, la parte di Windows che mostra le sue pagine, manca o è danneggiato su questo PC. I tuoi giochi e salvataggi non sono coinvolti.\n\nScaricare una copia separata da Microsoft, solo per questo launcher? Il download è di {size} MB e richiede {space} GB di spazio libero.",
    downloading: "Download di WebView2 da Microsoft...",
    unpacking: "Estrazione di WebView2...",
    no_space: "Non c'è abbastanza spazio libero su questa unità.",
    failed: "Non è stato possibile configurare WebView2 per il launcher.",
    own_failed: "Neanche la copia di WebView2 del launcher funziona.",
    open_page: "Aprire la pagina di WebView2 di Microsoft? Installa o ripara WebView2 da lì, poi riapri il launcher.",
    crashed: "Il launcher si è dovuto chiudere per un errore. Allega questo file di registro quando lo segnali.",
};

const JA: Texts = Texts {
    ask: "ページを表示するWindowsの機能「WebView2」がこのPCにないか壊れているため、ランチャーを開けません。ゲームとセーブデータに影響はありません。\n\nこのランチャー専用のコピーをMicrosoftからダウンロードしますか？ダウンロードは{size} MBで、{space} GBの空き容量が必要です。",
    downloading: "MicrosoftからWebView2をダウンロードしています...",
    unpacking: "WebView2を展開しています...",
    no_space: "このドライブの空き容量が足りません。",
    failed: "ランチャー用のWebView2を準備できませんでした。",
    own_failed: "ランチャー専用のWebView2も動作しません。",
    open_page: "MicrosoftのWebView2のページを開きますか？そこでWebView2をインストールまたは修復してから、ランチャーを開き直してください。",
    crashed: "エラーのためランチャーを終了します。報告の際は、このログファイルを添付してください。",
};

const KO: Texts = Texts {
    ask: "페이지를 표시하는 Windows 구성 요소인 WebView2가 이 PC에 없거나 손상되어 런처를 열 수 없습니다. 게임과 세이브에는 영향이 없습니다.\n\n이 런처 전용 사본을 Microsoft에서 다운로드할까요? 다운로드 크기는 {size} MB이며 {space} GB의 여유 공간이 필요합니다.",
    downloading: "Microsoft에서 WebView2 다운로드 중...",
    unpacking: "WebView2 압축 푸는 중...",
    no_space: "이 드라이브의 여유 공간이 부족합니다.",
    failed: "런처용 WebView2를 준비하지 못했습니다.",
    own_failed: "런처 전용 WebView2도 작동하지 않습니다.",
    open_page: "Microsoft의 WebView2 페이지를 열까요? 그곳에서 WebView2를 설치하거나 복구한 다음 런처를 다시 여세요.",
    crashed: "오류가 발생하여 런처를 닫아야 합니다. 신고할 때 이 로그 파일을 첨부해 주세요.",
};

const PT_BR: Texts = Texts {
    ask: "O launcher não pode abrir porque o WebView2, a parte do Windows que mostra as páginas dele, está ausente ou danificado neste PC. Seus jogos e saves não foram afetados.\n\nBaixar uma cópia separada da Microsoft, só para este launcher? O download tem {size} MB e precisa de {space} GB de espaço livre.",
    downloading: "Baixando o WebView2 da Microsoft...",
    unpacking: "Extraindo o WebView2...",
    no_space: "Não há espaço livre suficiente nesta unidade.",
    failed: "Não foi possível preparar o WebView2 para o launcher.",
    own_failed: "A cópia do WebView2 do launcher também não funciona.",
    open_page: "Abrir a página do WebView2 da Microsoft? Instale ou repare o WebView2 por lá e abra o launcher de novo.",
    crashed: "O launcher precisou fechar por causa de um erro. Anexe este arquivo de log quando relatar o problema.",
};

const ZH_CN: Texts = Texts {
    ask: "启动器无法打开：用来显示页面的 Windows 组件 WebView2 在这台电脑上缺失或已损坏。你的游戏和存档不受影响。\n\n要从 Microsoft 下载一份仅供本启动器使用的副本吗？下载大小为 {size} MB，需要 {space} GB 可用空间。",
    downloading: "正在从 Microsoft 下载 WebView2...",
    unpacking: "正在解压 WebView2...",
    no_space: "此驱动器的可用空间不足。",
    failed: "无法为启动器设置 WebView2。",
    own_failed: "启动器自带的 WebView2 副本也无法运行。",
    open_page: "要打开 Microsoft 的 WebView2 页面吗？请在那里安装或修复 WebView2，然后重新打开启动器。",
    crashed: "启动器因出错而必须关闭。报告问题时请附上此日志文件。",
};

const ZH_TW: Texts = Texts {
    ask: "啟動器無法開啟：用來顯示頁面的 Windows 元件 WebView2 在這台電腦上遺失或已損毀。你的遊戲和存檔不受影響。\n\n要從 Microsoft 下載一份僅供本啟動器使用的副本嗎？下載大小為 {size} MB，需要 {space} GB 可用空間。",
    downloading: "正在從 Microsoft 下載 WebView2...",
    unpacking: "正在解壓縮 WebView2...",
    no_space: "此磁碟機的可用空間不足。",
    failed: "無法為啟動器設定 WebView2。",
    own_failed: "啟動器專用的 WebView2 副本也無法運作。",
    open_page: "要開啟 Microsoft 的 WebView2 頁面嗎？請在那裡安裝或修復 WebView2，然後重新開啟啟動器。",
    crashed: "啟動器因發生錯誤而必須關閉。回報問題時請附上此記錄檔。",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_says_the_sizes_and_chinese_has_both_scripts() {
        for id in [0x0409, 0x0407, 0x0c0a, 0x040c, 0x0421, 0x0410, 0x0411, 0x0412, 0x0416, 0x0804, 0x0404] {
            let t = for_language(id);
            assert!(t.ask.contains("{size}") && t.ask.contains("{space}"), "{id:x}");
        }
        assert!(for_language(0x0404).ask.contains("啟動器") && for_language(0x0c04).ask.contains("啟動器"));
        assert!(for_language(0x0804).ask.contains("启动器"));
        assert!(for_language(0x0419).ask.starts_with("The launcher"));
    }
}
