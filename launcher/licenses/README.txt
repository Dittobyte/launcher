Licences and notices of the Dittobyte launcher
==============================================

The Dittobyte launcher is free software under the GNU General Public License, version 3 or later (LICENSE.txt in this folder). This
folder holds the licence text of every other component the launcher's package contains, one file per component, named
LICENSE.<component>.<licence>.txt.

  THIRD_PARTY_CRATES.txt      the Rust crates the launcher is built from, with the licence text of each
  appimage/                   Linux: the libraries inside the AppImage (GTK, WebKitGTK, GLib, libsoup and others, mostly LGPL):
                              LIBRARIES.txt (each file, its Ubuntu package and version), SOURCES.txt (where the source is, and the
                              written offer) and copyright/<package>.copyright

Pages: Instrument Sans, Nunito, Fredoka, Baloo 2 and Outfit (OFL 1.1), Lucide (ISC), Font Awesome Free (CC BY 4.0, MIT, OFL 1.1),
  @tauri-apps/api (MIT or Apache-2.0).
Mods: the Modtopia core (MIT).
Code adapted from pokopia-native (MIT).
Save editor: PokoHex (GPL-3.0) and BCnEncoder.Net (MIT or Unlicense; the data tool pokohex-extract).
Linux: the libraries inside the AppImage, under the LGPL-2.0, LGPL-2.1, LGPL-3.0 and GPL-2.0 (LICENSE.AppImage-libraries.*.txt) and
  the other licences in appimage/copyright/.

Source code
  The launcher: the release tag in https://github.com/Dittobyte/launcher.
  PokoHex: PokoHex-source-<commit>.tar.gz on the same release: its source at the commit the save editor is built from, with
    launcher.patch (the changes made to it) and build-pokohex.sh, the script that applies them and builds the editor and
    pokohex-extract.
  AppImage libraries: the Ubuntu source packages named in appimage/SOURCES.txt, and on request as that file states.
