#!/usr/bin/env python3
"""python3 .github/scripts/test_editor_update.py"""
import unittest

from editor_update import newest, with_section


def release(tag, **kw):
    return {'tag_name': tag, 'draft': False, 'prerelease': False, **kw}


class Update(unittest.TestCase):
    def test_only_a_finished_release_of_the_editor_counts(self):
        self.assertEqual(newest([release('v1.16.0-mods'), release('v1.9.0'), release('v1.15.0'), release('v2.0.0', prerelease=True),
                                 release('v3.0.0', draft=True)]), 'v1.15.0')
        self.assertIsNone(newest([release('mods')]))

    def test_a_section_goes_on_top(self):
        log, version = with_section('# Changelog\n\nText.\n\n## 1.1.0\n\n- A.\n\n## 1.0.9\n', 'v1.16.0')
        self.assertEqual(version, '1.1.1')
        self.assertTrue(log.startswith('# Changelog\n\nText.\n\n## 1.1.1\n\n- **Save Editor:** updated to [Pokopia Editor 1.16.0]'))
        self.assertIn('v1.16.0).\n\n## 1.1.0\n\n- A.', log)

    def test_what_was_unreleased_goes_out_with_it(self):
        log, version = with_section('# Changelog\n\n## Unreleased\n\n- New.\n\n## 1.1.0\n', 'v1.16.0')
        self.assertEqual(version, '1.1.1')
        self.assertNotIn('Unreleased', log)
        self.assertIn('v1.16.0).\n- New.\n\n## 1.1.0', log)
        log, _ = with_section('## Unreleased\n\n### Mods\n- New.\n\n## 1.1.0\n', 'v1.16.0')
        self.assertIn('v1.16.0).\n\n### Mods\n- New.', log)


if __name__ == '__main__':
    unittest.main()
