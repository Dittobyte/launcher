# Launcher notices

The Dittobyte launcher (0.27.0 and later) reads this file from the `main` branch and shows what is below. Edit it here on GitHub and
commit: players see the change within about 15 minutes while the launcher is open, or at its next start. No release is needed.

<!--
HOW TO ADD A NOTICE. Copy this block below the comment and change it:

## Co-op servers are down
- where: co-op
- kind: important

The relay is being repaired. Solo is not affected.

### de
title: Die Co-op-Server sind nicht erreichbar

Das Relay wird repariert. Solo ist nicht betroffen.

The heading is the title. Then the options, one per line, then an empty line, then the text (Markdown; links only to github.com).

- where     needed. One or more, with commas: everywhere, games (the start page), recompia, solo, co-op, link play, zonith, crest
- kind      info (default), warning or important (red)
- versions  only for some launcher versions, for example  <0.27.1   or   >=0.27.0 <0.28.0
- from      first day, for example 2027-01-05 (days count in UTC)
- until     last day, for example 2027-01-08. It then disappears by itself.
- close     yes (default) or no. A closed notice comes back when you change its text.
- buttons   one or more, with commas. Each does one of these when pressed:
              logs               Save logs
              report             Report a problem
              discord            Join Discord
              classic look       changes to the classic look (then the button changes back to the new look)
              new look           changes to the new look
              themes             opens Choose a theme
              launcher settings, mods, co-op, link play     opens that page
            Own words:  Turn mods off = mods       A link (github.com only):  Read more = https://github.com/...
            Launchers before 0.27.1 know only logs, report and discord, and leave out a notice with another button.
            Later ones leave out only the button they don't know.
- show      no hides the notice without deleting it
- id        only to replace a notice built into the launcher. There is one: coop-beta

Translations are optional: "### de" and so on (es ja fr it de pt-BR ko zh-CN zh-TW id). Without one, players read the English text.
Buttons without own words are translated already. For own words, add a line below the title:  buttons: Mods ausschalten, Mehr lesen

After a commit, a green tick next to it means the launcher can read the file. A red cross says what is wrong.
-->

## Game version 2.0.1a is no longer supported
- where: games, recompia
- kind: important

Recompia **0.28.11** and every update after it work only with game version **3.0.0**.

**Staying on 2.0.1a? Do not update Recompia.** Keep 0.28.10, the last version that runs it.

Moving to 3.0.0? Update your game to 3.0.0 first, then update Recompia. Your saves and co-op worlds from 2.0.1a open on 3.0.0.

### es
title: La versión 2.0.1a del juego ya no es compatible

Recompia **0.28.11** y todas las actualizaciones posteriores solo funcionan con la versión **3.0.0** del juego.

**¿Te quedas en la 2.0.1a? No actualices Recompia.** Conserva la 0.28.10, la última versión que la admite.

¿Pasas a la 3.0.0? Actualiza primero el juego a la 3.0.0 y después Recompia. Tus partidas y mundos cooperativos de la 2.0.1a se abren en la 3.0.0.

### ja
title: ゲームのバージョン 2.0.1a のサポートは終了します

Recompia **0.28.11** 以降のすべての更新は、ゲームのバージョン **3.0.0** でのみ動作します。

**2.0.1a を使い続ける場合は、Recompia を更新しないでください。** 2.0.1a に対応する最後のバージョン 0.28.10 をそのままお使いください。

3.0.0 に移る場合は、先にゲームを 3.0.0 に更新してから Recompia を更新してください。2.0.1a のセーブデータと協力プレイのワールドは 3.0.0 で開けます。

### fr
title: La version 2.0.1a du jeu n'est plus prise en charge

Recompia **0.28.11** et toutes les mises à jour suivantes fonctionnent uniquement avec la version **3.0.0** du jeu.

**Vous restez sur la 2.0.1a ? Ne mettez pas Recompia à jour.** Gardez la 0.28.10, la dernière version compatible.

Vous passez à la 3.0.0 ? Mettez d'abord le jeu à jour en 3.0.0, puis Recompia. Vos sauvegardes et vos mondes coop de la 2.0.1a s'ouvrent avec la 3.0.0.

### it
title: La versione 2.0.1a del gioco non è più supportata

Recompia **0.28.11** e tutti gli aggiornamenti successivi funzionano solo con la versione **3.0.0** del gioco.

**Vuoi restare alla 2.0.1a? Non aggiornare Recompia.** Tieni la 0.28.10, l'ultima versione che la supporta.

Vuoi passare alla 3.0.0? Aggiorna prima il gioco alla 3.0.0, poi Recompia. I salvataggi e i mondi co-op della 2.0.1a si aprono con la 3.0.0.

### de
title: Die Spielversion 2.0.1a wird nicht mehr unterstützt

Recompia **0.28.11** und alle späteren Updates laufen nur noch mit der Spielversion **3.0.0**.

**Du bleibst bei 2.0.1a? Dann aktualisiere Recompia nicht.** Behalte 0.28.10, die letzte Version dafür.

Du wechselst zu 3.0.0? Aktualisiere zuerst das Spiel auf 3.0.0, dann Recompia. Deine Spielstände und Koop-Welten aus 2.0.1a lassen sich mit 3.0.0 öffnen.

### pt-BR
title: A versão 2.0.1a do jogo não é mais compatível

O Recompia **0.28.11** e todas as atualizações seguintes funcionam somente com a versão **3.0.0** do jogo.

**Vai continuar na 2.0.1a? Não atualize o Recompia.** Fique com a 0.28.10, a última versão compatível.

Vai passar para a 3.0.0? Atualize primeiro o jogo para a 3.0.0 e depois o Recompia. Seus saves e mundos co-op da 2.0.1a abrem na 3.0.0.

### ko
title: 게임 버전 2.0.1a는 더 이상 지원되지 않습니다

Recompia **0.28.11**과 이후의 모든 업데이트는 게임 버전 **3.0.0**에서만 작동합니다.

**2.0.1a를 계속 사용하려면 Recompia를 업데이트하지 마세요.** 2.0.1a를 지원하는 마지막 버전인 0.28.10을 그대로 사용하세요.

3.0.0으로 옮기려면 먼저 게임을 3.0.0으로 업데이트한 다음 Recompia를 업데이트하세요. 2.0.1a의 세이브와 협동 월드는 3.0.0에서 열립니다.

### zh-CN
title: 不再支持游戏版本 2.0.1a

Recompia **0.28.11** 及之后的所有更新仅支持游戏版本 **3.0.0**。

**如果要继续使用 2.0.1a，请不要更新 Recompia。** 请保留 0.28.10，这是支持它的最后一个版本。

如果要换到 3.0.0，请先将游戏更新到 3.0.0，再更新 Recompia。2.0.1a 的存档和联机世界可以在 3.0.0 中打开。

### zh-TW
title: 不再支援遊戲版本 2.0.1a

Recompia **0.28.11** 及之後的所有更新僅支援遊戲版本 **3.0.0**。

**如果要繼續使用 2.0.1a，請不要更新 Recompia。** 請保留 0.28.10，這是支援它的最後一個版本。

如果要換到 3.0.0，請先將遊戲更新到 3.0.0，再更新 Recompia。2.0.1a 的存檔和連線世界可以在 3.0.0 中開啟。

### id
title: Versi game 2.0.1a tidak lagi didukung

Recompia **0.28.11** dan semua pembaruan setelahnya hanya berfungsi dengan versi game **3.0.0**.

**Tetap memakai 2.0.1a? Jangan perbarui Recompia.** Tetap gunakan 0.28.10, versi terakhir yang mendukungnya.

Pindah ke 3.0.0? Perbarui game ke 3.0.0 terlebih dahulu, lalu perbarui Recompia. Save dan dunia co-op dari 2.0.1a dapat dibuka di 3.0.0.

## Co-op is still in beta.
- id: coop-beta
- where: co-op
- kind: warning
- close: no
- buttons: logs, report

Things can go wrong, and a co-op world can lose progress. Your single-player saves are not changed: co-op worlds are kept apart, and a world made from a save uses a copy. If something goes wrong, save the logs and attach them to your report.

## Pick your theme
- where: games, solo
- versions: >=0.27.1
- buttons: themes, classic look

The launcher now has 12 themes, from frosted Ocean to neon Arcade. Change it any time with the palette button at the top. **Classic** brings back the look of the older launcher.

### es
title: Elige tu tema

El launcher tiene ahora 12 temas, desde Océano, con efecto de cristal, hasta Recreativa, con neones. Cámbialo cuando quieras con el botón de la paleta, arriba. **Clásico** recupera el aspecto del launcher anterior.

### ja
title: テーマを選べます

ランチャーに、すりガラス風のオーシャンからネオンのアーケードまで、12 種類のテーマが加わりました。上のパレットのボタンでいつでも変更できます。**クラシック** を選ぶと以前のランチャーの見た目に戻ります。

### fr
title: Choisissez votre thème

Le launcher propose maintenant 12 thèmes, d'Océan, en verre dépoli, à Arcade, tout en néons. Changez-en à tout moment avec le bouton en forme de palette, en haut. **Classique** rétablit l'apparence de l'ancien launcher.

### it
title: Scegli il tuo tema

Il launcher ha ora 12 temi, da Oceano, in vetro satinato, a Sala giochi, al neon. Cambialo quando vuoi con il pulsante della tavolozza in alto. **Classico** riporta l'aspetto del vecchio launcher.

### de
title: Wähle dein Design

Der Launcher hat jetzt 12 Designs, von Ozean mit Milchglas bis Spielhalle mit Neonfarben. Du kannst es jederzeit mit dem Paletten-Knopf oben ändern. **Klassisch** bringt das Aussehen des älteren Launchers zurück.

### pt-BR
title: Escolha seu tema

O launcher agora tem 12 temas, do Oceano, com vidro fosco, ao Fliperama, em neon. Mude quando quiser com o botão da paleta, no topo. **Clássico** traz de volta a aparência do launcher antigo.

### ko
title: 테마를 골라 보세요

이제 런처에 반투명 유리 느낌의 오션부터 네온 느낌의 아케이드까지 12가지 테마가 있습니다. 위쪽의 팔레트 버튼으로 언제든지 바꿀 수 있습니다. **클래식**을 고르면 이전 런처의 모양으로 돌아갑니다.

### zh-CN
title: 选择你的主题

启动器现在有 12 个主题，从磨砂玻璃风格的海洋到霓虹风格的街机。你可以随时点击顶部的调色板按钮更换。选择 **经典** 可恢复旧版启动器的外观。

### zh-TW
title: 選擇你的主題

啟動器現在有 12 個主題，從磨砂玻璃風格的海洋到霓虹風格的街機。你可以隨時點擊頂部的調色盤按鈕更換。選擇 **經典** 可恢復舊版啟動器的外觀。

### id
title: Pilih tema Anda

Launcher kini punya 12 tema, dari Samudra bergaya kaca buram hingga Arkade bergaya neon. Ubah kapan saja dengan tombol palet di atas. **Klasik** mengembalikan tampilan launcher lama.
