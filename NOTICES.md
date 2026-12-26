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
              launcher settings, mods, co-op, link play     opens that page
            Own words:  Turn mods off = mods       A link (github.com only):  Read more = https://github.com/...
            Launchers before 0.27.1 know only logs, report and discord, and leave out a notice with another button.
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
- versions: >=0.27.1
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
