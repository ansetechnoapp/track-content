import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


TOOLS_DIR = Path(__file__).resolve().parents[1] / "tools"
sys.path.insert(0, str(TOOLS_DIR))

import capcut_split  # noqa: E402


def make_project() -> dict:
    segment = {
        "id": "SEGMENT-ORIGINAL",
        "material_id": "MEDIA-1",
        "target_timerange": {"start": 0, "duration": 10_000_000},
        "source_timerange": {"start": 20_000_000, "duration": 20_000_000},
        "render_timerange": {"start": 0, "duration": 0},
        "speed": 2.0,
        "clip": {"alpha": 1},
    }
    return {
        "id": "PROJECT-1",
        "version": 360000,
        "new_version": "181.0.0",
        "duration": 10_000_000,
        "fps": 30,
        "platform": {"app_source": "cc", "app_version": "9.2.0", "os": "windows"},
        "tracks": [{"id": "TRACK-1", "type": "video", "segments": [segment]}],
        "materials": {"videos": [{"id": "MEDIA-1"}]},
    }


class CapCutSplitTests(unittest.TestCase):
    def test_bundled_isolated_runtime_loads_capcut_adapter_for_cli_help(self):
        repository = Path(__file__).resolve().parents[1]
        bundled_python = repository / "native" / "track-content-desktop" / "runtime" / "python" / "python.exe"
        if not bundled_python.is_file():
            self.skipTest("Le runtime Python autonome Windows n’est pas assemblé dans ce checkout.")

        result = subprocess.run(
            [str(bundled_python), str(TOOLS_DIR / "capcut_split.py"), "--help"],
            cwd=repository,
            capture_output=True,
            text=True,
            timeout=20,
            check=False,
        )

        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("usage:", result.stdout.lower())

    def test_timecode_snaps_to_frame(self):
        self.assertEqual(capcut_split.parse_time_us("00:00:01.001", 30), 1_000_000)
        self.assertEqual(capcut_split.parse_time_us("1.016", 30), 1_000_000)
        self.assertEqual(capcut_split.parse_time_us("1.018", 30), 1_033_333)

    def test_split_preserves_media_and_maps_source_by_speed(self):
        left, right = capcut_split.split_segment(make_project()["tracks"][0]["segments"][0], 3_000_000)
        self.assertEqual(left["target_timerange"], {"start": 0, "duration": 3_000_000})
        self.assertEqual(right["target_timerange"], {"start": 3_000_000, "duration": 7_000_000})
        self.assertEqual(left["source_timerange"], {"start": 20_000_000, "duration": 6_000_000})
        self.assertEqual(right["source_timerange"], {"start": 26_000_000, "duration": 14_000_000})
        self.assertEqual(left["material_id"], right["material_id"])
        self.assertNotEqual(left["id"], right["id"])

    def test_multiple_cuts_are_applied_in_timeline_order(self):
        track, applied = capcut_split.split_track(make_project()["tracks"][0], [3_000_000, 7_000_000])
        self.assertEqual(applied, [3_000_000, 7_000_000])
        self.assertEqual(
            [(segment["target_timerange"]["start"], segment["target_timerange"]["duration"]) for segment in track["segments"]],
            [(0, 3_000_000), (3_000_000, 4_000_000), (7_000_000, 3_000_000)],
        )

    def test_remove_ripple_drops_ranges_and_preserves_source_mapping(self):
        track, removed = capcut_split.remove_ripple_track(
            make_project()["tracks"][0],
            [(2_000_000, 4_000_000)],
        )
        self.assertEqual(removed, 2_000_000)
        self.assertEqual(
            [(segment["target_timerange"]["start"], segment["target_timerange"]["duration"]) for segment in track["segments"]],
            [(0, 2_000_000), (2_000_000, 6_000_000)],
        )
        self.assertEqual(track["segments"][1]["source_timerange"], {"start": 28_000_000, "duration": 12_000_000})

    def test_remove_ripple_handles_text_tracks_without_source_ranges(self):
        track = {
            "id": "TEXT-TRACK",
            "type": "text",
            "segments": [{
                "id": "TEXT-1",
                "target_timerange": {"start": 1_000_000, "duration": 8_000_000},
            }],
        }
        updated, _ = capcut_split.remove_ripple_track(track, [(2_000_000, 4_000_000)])
        self.assertEqual(
            [(segment["target_timerange"]["start"], segment["target_timerange"]["duration"]) for segment in updated["segments"]],
            [(1_000_000, 1_000_000), (2_000_000, 5_000_000)],
        )

    def test_separate_track_puts_kept_and_removed_pieces_on_two_tracks(self):
        tracks, marked = capcut_split.separate_track(
            make_project()["tracks"][0],
            [(2_000_000, 4_000_000)],
        )

        self.assertEqual(marked, 2_000_000)
        self.assertEqual([track["name"].split(" · ")[-1] for track in tracks], ["À CONSERVER", "À SUPPRIMER"])
        self.assertEqual(
            [(segment["target_timerange"]["start"], segment["target_timerange"]["duration"]) for segment in tracks[0]["segments"]],
            [(0, 2_000_000), (4_000_000, 6_000_000)],
        )
        self.assertEqual(
            [(segment["target_timerange"]["start"], segment["target_timerange"]["duration"]) for segment in tracks[1]["segments"]],
            [(2_000_000, 2_000_000)],
        )
        self.assertNotEqual(tracks[0]["id"], tracks[1]["id"])

    def test_project_mirrors_are_discovered(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            nested = project_dir / "Timelines" / "PROJECT-1"
            nested.mkdir(parents=True)
            content = json.dumps(make_project(), separators=(",", ":"))
            for path in (project_dir / "draft_content.json", project_dir / "template-2.tmp", nested / "draft_content.json"):
                path.write_text(content, encoding="utf-8")
            candidates = capcut_split.discover_timeline_candidates(project_dir)
            self.assertEqual(len(candidates), 3)
            self.assertEqual(capcut_split.choose_canonical(candidates).path.name, "draft_content.json")

    def test_unknown_schema_is_write_blocked(self):
        project = make_project()
        project["version"] = 360001
        with self.assertRaises(capcut_split.CapCutError):
            capcut_split.select_adapter(project, [], writing=True)

    def test_backup_is_created_outside_external_project(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            project_dir.mkdir()
            (project_dir / "draft_content.json").write_text("{}", encoding="utf-8")
            backup = capcut_split.create_backup(project_dir)
            self.assertTrue((backup / "draft_content.json").is_file())
            self.assertNotEqual(backup, project_dir)


if __name__ == "__main__":
    unittest.main()
