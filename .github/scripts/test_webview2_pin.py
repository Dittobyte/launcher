#!/usr/bin/env python3
"""python3 .github/scripts/test_webview2_pin.py"""
import unittest

from webview2_pin import newest

BASE = 'https://msedge.sf.dl.delivery.mp.microsoft.com/filestreamingservice/files/bedba21e-005c-4139-81c2-3d01146d4940/Microsoft.WebView2.FixedVersionRuntime.'


class Pin(unittest.TestCase):
    def test_the_newest_x64_package_counts(self):
        links = [BASE + v + '.cab' for v in ('99.0.1.2.x64', '159.0.4402.78.x64', '160.0.1.1.arm64', '158.0.4370.61.x64')]
        want = ('159.0.4402.78', links[1])
        self.assertEqual(newest(' '.join(links)), want)
        self.assertEqual(newest(','.join(links).replace('/', '\\u002F')), want)
        self.assertIsNone(newest('https://example.com/Microsoft.WebView2.FixedVersionRuntime.1.2.3.4.x64.cab'))


if __name__ == '__main__':
    unittest.main()
