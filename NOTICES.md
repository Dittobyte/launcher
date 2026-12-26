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
              themes             opens Choose a theme (0.27.2 and later)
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

## Co-op is still in beta.
- id: coop-beta
- where: co-op
- kind: warning
- close: no
- buttons: logs, report

Things can go wrong, and a co-op world can lose progress. Your single-player saves are not changed: co-op worlds are kept apart, and a world made from a save uses a copy. If something goes wrong, save the logs and attach them to your report.

## Prefer the old look?
- where: games, solo
- versions: >=0.27.1 <0.27.2
- buttons: classic look

The button brings back the layout and colours of the older launcher. Everything else stays the same. You can change it any time in **Launcher settings > General > Look**.

### es
title: ¿Prefieres el aspecto anterior?

El botón recupera la disposición y los colores del launcher anterior. Todo lo demás sigue igual. Puedes cambiarlo cuando quieras en **Ajustes del launcher > General > Aspecto**.

### ja
title: 以前の見た目のほうが好きですか？

ボタンを押すと、以前のランチャーの配置と色に戻ります。ほかはすべて同じです。**ランチャー設定 > 一般 > 見た目** でいつでも変更できます。

### fr
title: Vous préférez l'ancienne apparence ?

Le bouton rétablit la disposition et les couleurs de l'ancien launcher. Tout le reste est identique. Vous pouvez changer à tout moment dans **Paramètres du launcher > Général > Apparence**.

### it
title: Preferisci il vecchio aspetto?

Il pulsante riporta la disposizione e i colori del vecchio launcher. Tutto il resto resta uguale. Puoi cambiarlo quando vuoi in **Impostazioni launcher > Generali > Aspetto**.

### de
title: Gefällt dir das alte Aussehen besser?

Der Knopf bringt Aufbau und Farben des älteren Launchers zurück. Alles andere bleibt gleich. Du kannst es jederzeit unter **Launcher-Einstellungen > Allgemein > Aussehen** ändern.

### pt-BR
title: Prefere a aparência antiga?

O botão traz de volta o layout e as cores do launcher antigo. Todo o resto continua igual. Você pode mudar quando quiser em **Configurações do launcher > Geral > Aparência**.

### ko
title: 이전 모양이 더 좋으신가요?

버튼을 누르면 이전 런처의 배치와 색상으로 돌아갑니다. 나머지는 모두 그대로입니다. **런처 설정 > 일반 > 모양**에서 언제든지 바꿀 수 있습니다.

### zh-CN
title: 更喜欢旧外观？

点击按钮即可恢复旧版启动器的布局和颜色，其他一切不变。你可以随时在 **启动器设置 > 常规 > 外观** 中更改。

### zh-TW
title: 更喜歡舊外觀？

點擊按鈕即可恢復舊版啟動器的版面與顏色，其他一切不變。你可以隨時在 **啟動器設定 > 一般 > 外觀** 中變更。

### id
title: Lebih suka tampilan lama?

Tombol ini mengembalikan tata letak dan warna launcher lama. Yang lain tetap sama. Anda bisa mengubahnya kapan saja di **Pengaturan launcher > Umum > Tampilan**.

## Pick your theme
- where: games, solo
- versions: >=0.27.2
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
