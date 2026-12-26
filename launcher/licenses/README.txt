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
The layout of the game's save, for the count of creatures at home: PokoHex (GPL-3.0).
Save editor (tools/pokohex/editor.tar.gz): Pokopia Editor by cycalo (GPL-3.0), with Qt and PySide6 (LGPL-3.0), Python (PSF), Pillow
  (MIT-CMU) and the PyInstaller starter (GPL-2.0 with an exception for programs built with it). The licence texts are in the archive:
  editor/lib/LICENSE, editor/lib/CREDITS.md and editor/licenses/.
Linux: the libraries inside the AppImage, under the LGPL-2.0, LGPL-2.1, LGPL-3.0 and GPL-2.0 (LICENSE.AppImage-libraries.*.txt) and
  the other licences in appimage/copyright/.

Source code
  The launcher: the release tag in https://github.com/Dittobyte/launcher.
  Pokopia Editor: Pokopia-Editor-source-<release>.tar.gz on the same release: its source at the commit the save editor is built from,
    and launcher-editor/, the launcher's part and the script that builds it. The Qt libraries are unchanged; editor/licenses/SOURCES.txt
    says where their source is.
  AppImage libraries: the Ubuntu source packages named in appimage/SOURCES.txt, and on request as that file states.
