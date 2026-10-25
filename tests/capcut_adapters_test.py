import json
import copy
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


TOOLS_DIR = Path(__file__).resolve().parents[1] / "tools"
sys.path.insert(0, str(TOOLS_DIR))

import capcut_split  # noqa: E402
import capcut_transitions_all  # noqa: E402
from capcut_adapters import default_registry  # noqa: E402


def make_project(version: str = "9.2.0", schema: int = 360000) -> dict:
    return {
        "id": "PROJECT-1",
        "version": schema,
        "duration": 10_000_000,
        "fps": 30,
        "platform": {"app_source": "cc", "app_version": version, "os": "windows"},
        "tracks": [{
            "id": "TRACK-1",
            "type": "video",
            "segments": [{
                "id": "SEGMENT-1",
                "material_id": "MEDIA-1",
                "target_timerange": {"start": 0, "duration": 10_000_000},
                "source_timerange": {"start": 0, "duration": 10_000_000},
            }],
        }],
        "materials": {"videos": [{"id": "MEDIA-1"}]},
    }


def write_mirrored_project(project_dir: Path, project: dict) -> None:
    nested = project_dir / "Timelines" / "PROJECT-1"
    nested.mkdir(parents=True)
    content = json.dumps(project, separators=(",", ":"))
    for path in (
        project_dir / "draft_content.json",
        project_dir / "template-2.tmp",
        nested / "draft_content.json",
    ):
        path.write_text(content, encoding="utf-8")


class CapCutAdapterTests(unittest.TestCase):
    def test_all_transition_sequence_covers_arbitrary_boundary_count(self):
        sequence = capcut_transitions_all.sequence_for_boundaries(40)
        self.assertEqual(len(sequence), 40)
        self.assertEqual(sequence[0], sequence[-1])

    def test_custom_transition_sequence_repeats_and_rejects_unknown_slugs(self):
        project = make_project()
        segments = [
            {
                "id": f"SEGMENT-{index}",
                "material_id": "MEDIA-1",
                "target_timerange": {"start": index * 1_000_000, "duration": 1_000_000},
                "source_timerange": {"start": index * 1_000_000, "duration": 1_000_000},
            }
            for index in range(4)
        ]
        project["duration"] = 4_000_000
        base_track = project["tracks"][0]
        project["tracks"] = [
            {**base_track, "id": "TRACK-1", "segments": [segment.copy() for segment in segments]},
            {**base_track, "id": "TRACK-2", "segments": [segment.copy() for segment in segments]},
        ]
        transition_info = {
            "name": "Transition de test",
            "category": "Glissement",
            "default_duration_s": 1.0,
            "is_overlap": True,
        }
        with patch.object(capcut_transitions_all, "cached_transition_info", return_value=transition_info):
            plan = capcut_transitions_all.make_plan(
                project,
                transition_sequence=("fondu-panneau", "flou-focalisation"),
            )
        self.assertEqual(
            [assignment["slug"] for assignment in plan["assignments"]],
            ["fondu-panneau", "flou-focalisation", "fondu-panneau"],
        )
        with self.assertRaises(capcut_transitions_all.CapCutError):
            capcut_transitions_all.make_plan(project, transition_sequence=("inconnu",))

    def test_remove_all_transitions_keeps_tracks_segments_and_non_transition_refs(self):
        project = make_project()
        segments = [
            {
                "id": f"SEGMENT-{index}",
                "material_id": "MEDIA-1",
                "target_timerange": {"start": index * 1_000_000, "duration": 1_000_000},
                "source_timerange": {"start": index * 1_000_000, "duration": 1_000_000},
                "extra_material_refs": ["MEDIA-1"] + (["TRANSITION-1"] if index == 0 else ["TRANSITION-2"] if index == 1 else []),
            }
            for index in range(3)
        ]
        project["duration"] = 3_000_000
        base_track = project["tracks"][0]
        project["tracks"] = [
            {**base_track, "id": "TRACK-1", "segments": copy.deepcopy(segments)},
            {**base_track, "id": "TRACK-2", "segments": copy.deepcopy(segments)},
        ]
        project["materials"]["transitions"] = [
            {"id": "TRANSITION-1", "type": "transition"},
            {"id": "TRANSITION-2", "type": "transition"},
        ]

        plan = capcut_transitions_all.make_remove_all_plan(project)
        removed_references, removed_materials = capcut_transitions_all.remove_all_transitions(project)

        self.assertEqual(plan["existing_transition_reference_count"], 4)
        self.assertEqual(plan["existing_transition_material_count"], 2)
        self.assertEqual((removed_references, removed_materials), (4, 2))
        self.assertEqual([len(track["segments"]) for track in project["tracks"]], [3, 3])
        self.assertTrue(all(segment["extra_material_refs"] == ["MEDIA-1"] for track in project["tracks"] for segment in track["segments"]))
        self.assertEqual(project["materials"]["transitions"], [])
        self.assertEqual(capcut_transitions_all.existing_transition_count(project), 0)

    def test_registry_matches_numeric_9_2_version(self):
        registry = default_registry()
        decision = registry.resolve(make_project(), (9, 2, 0, 0), operation="split")
        self.assertTrue(decision.supported)
        self.assertEqual(decision.adapter_id, "capcut-windows-9.2.x")

    def test_9_5_adapter_only_enables_inspection_and_manifest_cut_repair(self):
        registry = default_registry()
        project = make_project(version="9.5.0")
        inspect = registry.resolve(project, (9, 5, 0, 4050), operation="inspect")
        repair = registry.resolve(project, (9, 5, 0, 4050), operation="cut-repair")
        generic_split = registry.resolve(project, (9, 5, 0, 4050), operation="split")

        self.assertTrue(inspect.supported)
        self.assertTrue(repair.supported)
        self.assertEqual(repair.adapter_id, "capcut-windows-9.5-cut-repair")
        self.assertFalse(generic_split.supported)

    def test_registry_allows_v2_remove_ripple_operation(self):
        registry = default_registry()
        decision = registry.resolve(make_project(), (9, 2, 0, 0), operation="remove-ripple")
        self.assertTrue(decision.supported)
        self.assertTrue(decision.operation_supported)

    def test_registry_allows_v2_separate_operation(self):
        registry = default_registry()
        decision = registry.resolve(make_project(), (9, 2, 0, 0), operation="separate")
        self.assertTrue(decision.supported)
        self.assertTrue(decision.operation_supported)

    def test_registry_refuses_unknown_version_and_schema(self):
        registry = default_registry()
        version_decision = registry.resolve(make_project(version="9.10.0"), (9, 10, 0, 0), operation="split")
        schema_decision = registry.resolve(make_project(schema=360001), (9, 2, 0, 0), operation="split")
        self.assertFalse(version_decision.supported)
        self.assertFalse(schema_decision.supported)

    def test_preflight_calculates_without_writing(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            before = {
                path: path.read_bytes()
                for path in project_dir.rglob("*")
                if path.is_file()
            }

            result = capcut_split.build_split_preflight(project_dir, [3_000_000], None, None, False)

            self.assertTrue(result.ok)
            self.assertTrue(result.report["timeline_fingerprint"])
            self.assertEqual(result.report["plan"]["new_segment_counts"], {"TRACK-1": 2})
            after = {path: path.read_bytes() for path in before}
            self.assertEqual(before, after)

    def test_project_version_wins_over_newer_installed_capcut_version(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project(version="9.2.0"))
            with patch.object(capcut_split, "installed_capcut_version", return_value=capcut_split.AppVersion(9, 3, 0, 3970)):
                result = capcut_split.build_split_preflight(project_dir, [3_000_000], None, None, False)

            self.assertTrue(result.ok)
            self.assertEqual(result.report["adapter"], "capcut-windows-9.2.x")

    def test_apply_refuses_divergent_mirrors_before_backup(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            divergent = project_dir / "template-2.tmp"
            divergent.write_text(divergent.read_text(encoding="utf-8") + "\n", encoding="utf-8")
            before = divergent.read_bytes()

            result = capcut_split.build_split_preflight(project_dir, [3_000_000], None, None, False)
            self.assertFalse(result.ok)
            with self.assertRaises(capcut_split.CapCutError):
                capcut_split.apply_split(project_dir, [3_000_000], None, None, False)
            self.assertEqual(divergent.read_bytes(), before)
            self.assertEqual(list(project_dir.parent.glob("draft.capcut-backup-*")), [])

    def test_apply_writes_all_mirrors_and_creates_backup(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            with patch.object(capcut_split, "running_capcut_processes", return_value=[]):
                result = capcut_split.apply_split(project_dir, [3_000_000], None, None, False)

            self.assertEqual(result["new_segment_counts"], {"TRACK-1": 2})
            self.assertTrue(Path(result["backup"]).is_dir())
            candidates = capcut_split.discover_timeline_candidates(project_dir)
            self.assertEqual(len({item.sha256 for item in candidates}), 1)
            self.assertEqual(len(candidates[0].data["tracks"][0]["segments"]), 2)

    def test_separate_preflight_is_read_only_and_creates_two_tracks(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            before = {
                path: path.read_bytes()
                for path in project_dir.rglob("*")
                if path.is_file()
            }

            result = capcut_split.build_separate_preflight(project_dir, [(2_000_000, 4_000_000)])

            self.assertTrue(result.ok)
            self.assertEqual(result.report["plan"]["created_track_count"], 2)
            self.assertEqual(result.report["plan"]["new_duration_us"], 10_000_000)
            self.assertEqual(len(result.planned_data["tracks"]), 2)
            self.assertEqual(result.planned_data["tracks"][0]["name"].split(" · ")[-1], "À CONSERVER")
            self.assertEqual(result.planned_data["tracks"][1]["name"].split(" · ")[-1], "À SUPPRIMER")
            after = {path: path.read_bytes() for path in before}
            self.assertEqual(before, after)

    def test_apply_separate_writes_two_tracks_and_keeps_duration(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            with patch.object(capcut_split, "running_capcut_processes", return_value=[]):
                result = capcut_split.apply_separate(project_dir, [(2_000_000, 4_000_000)])

            self.assertEqual(result["operation"], "separate")
            self.assertEqual(result["original_duration_us"], 10_000_000)
            self.assertEqual(result["new_duration_us"], 10_000_000)
            self.assertEqual(result["created_track_count"], 2)
            self.assertTrue(result["timeline_fingerprint_before"])
            self.assertTrue(result["timeline_fingerprint_after"])
            self.assertNotEqual(result["timeline_fingerprint_before"], result["timeline_fingerprint_after"])
            self.assertTrue(Path(result["backup"]).is_dir())
            candidates = capcut_split.discover_timeline_candidates(project_dir)
            self.assertEqual(len({item.sha256 for item in candidates}), 1)
            self.assertEqual(len(candidates[0].data["tracks"]), 2)
            self.assertEqual(candidates[0].data["tracks"][0]["name"].split(" · ")[-1], "À CONSERVER")
            self.assertEqual(candidates[0].data["tracks"][1]["name"].split(" · ")[-1], "À SUPPRIMER")

    def test_three_category_separation_creates_human_non_human_and_rest_tracks(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            category_ranges = [
                (1_000_000, 3_000_000, capcut_split.THREE_TRACK_LABELS[0]),
                (4_000_000, 6_000_000, capcut_split.THREE_TRACK_LABELS[1]),
            ]

            result = capcut_split.build_separate_preflight(
                project_dir,
                [(1_000_000, 3_000_000), (4_000_000, 6_000_000)],
                category_ranges=category_ranges,
            )

            self.assertTrue(result.ok)
            self.assertEqual(result.report["plan"]["category_labels"], list(capcut_split.THREE_TRACK_LABELS))
            self.assertEqual(result.report["plan"]["category_count"], 3)
            self.assertEqual(result.report["plan"]["category_duration_us"], {
                capcut_split.THREE_TRACK_LABELS[0]: 2_000_000,
                capcut_split.THREE_TRACK_LABELS[1]: 2_000_000,
                capcut_split.THREE_TRACK_LABELS[2]: 0,
            })
            self.assertEqual(result.report["plan"]["created_track_count"], 3)
            self.assertEqual(
                [track["name"] for track in result.planned_data["tracks"]],
                [
                    "[V1 · 01] PAROLE + HUMAIN",
                    "[V1 · 02] PAROLE + SANS HUMAIN",
                    "[V1 · 03] RESTE",
                ],
            )
            self.assertEqual(
                [(segment["target_timerange"]["start"], segment["target_timerange"]["duration"]) for segment in result.planned_data["tracks"][2]["segments"]],
                [(0, 1_000_000), (3_000_000, 1_000_000), (6_000_000, 4_000_000)],
            )

    def test_append_separation_preserves_original_tracks_and_assigns_unique_ids(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            project = make_project()
            project["tracks"].append({"id": "AUDIO-1", "type": "audio", "segments": [], "custom": {"kept": True}})
            write_mirrored_project(project_dir, project)
            result = capcut_split.apply_separate(
                project_dir, [(1_000_000, 3_000_000)],
                [(1_000_000, 3_000_000, capcut_split.THREE_TRACK_LABELS[0])],
                preserve_original_tracks=True,
            )
            written = json.loads((project_dir / "draft_content.json").read_text(encoding="utf-8"))
            self.assertEqual(written["tracks"][:2], project["tracks"])
            self.assertEqual(len(written["tracks"]), 5)
            self.assertTrue(result["existing_tracks_preserved"])
            self.assertEqual(result["created_track_count"], 3)
            ids = [segment["id"] for track in written["tracks"] for segment in track["segments"]]
            self.assertEqual(len(ids), len(set(ids)))
            self.assertEqual((project_dir / "draft_content.json").read_bytes(), (project_dir / "template-2.tmp").read_bytes())

    def test_append_separation_does_not_relax_version_guards(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project(version="9.5.0"))
            before = (project_dir / "draft_content.json").read_bytes()
            result = capcut_split.build_separate_preflight(
                project_dir, [(1_000_000, 3_000_000)],
                category_ranges=[(1_000_000, 3_000_000, capcut_split.THREE_TRACK_LABELS[0])],
                preserve_original_tracks=True,
            )
            self.assertFalse(result.ok)
            self.assertEqual((project_dir / "draft_content.json").read_bytes(), before)

    def test_apply_three_category_separation_writes_all_three_tracks(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            category_ranges = [
                (1_000_000, 3_000_000, capcut_split.THREE_TRACK_LABELS[0]),
                (4_000_000, 6_000_000, capcut_split.THREE_TRACK_LABELS[1]),
            ]

            with patch.object(capcut_split, "running_capcut_processes", return_value=[]):
                result = capcut_split.apply_separate(
                    project_dir,
                    [(1_000_000, 3_000_000), (4_000_000, 6_000_000)],
                    category_ranges,
                )

            self.assertEqual(result["category_count"], 3)
            self.assertEqual(result["created_track_count"], 3)
            self.assertEqual(result["category_labels"], list(capcut_split.THREE_TRACK_LABELS))
            candidates = capcut_split.discover_timeline_candidates(project_dir)
            self.assertEqual(len(candidates[0].data["tracks"]), 3)

    def test_three_category_separation_only_rewrites_video_tracks_and_preserves_effects(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            project = make_project()
            effect = {
                "id": "EFFECT-1",
                "type": "effect",
                "name": "Effet original",
                "segments": [{
                    "id": "EFFECT-SEGMENT-1",
                    "material_id": "EFFECT-1",
                    "target_timerange": {"start": 0, "duration": 10_000_000},
                }],
            }
            project["tracks"].append(effect)
            write_mirrored_project(project_dir, project)

            result = capcut_split.build_separate_preflight(
                project_dir,
                [(1_000_000, 3_000_000)],
                category_ranges=[(1_000_000, 3_000_000, capcut_split.THREE_TRACK_LABELS[0])],
            )

            self.assertTrue(result.ok)
            self.assertEqual(result.report["plan"]["created_track_count"], 3)
            self.assertEqual([track["type"] for track in result.planned_data["tracks"]], ["video", "video", "video", "effect"])
            self.assertEqual(result.planned_data["tracks"][-1], effect)
            self.assertEqual(
                [track["name"] for track in result.planned_data["tracks"][:3]],
                ["[V1 · 01] PAROLE + HUMAIN", "[V1 · 02] PAROLE + SANS HUMAIN", "[V1 · 03] RESTE"],
            )

    def test_direct_remove_refuses_mixed_tracks_to_prevent_drift(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            project = make_project()
            project["tracks"].append({
                "id": "EFFECT-1",
                "type": "effect",
                "segments": [{
                    "id": "EFFECT-SEGMENT-1",
                    "material_id": "EFFECT-1",
                    "target_timerange": {"start": 0, "duration": 10_000_000},
                }],
            })
            write_mirrored_project(project_dir, project)

            result = capcut_split.build_remove_preflight(project_dir, [(1_000_000, 2_000_000)])

            self.assertFalse(result.ok)
            checks = {check["name"]: check for check in result.report["checks"]}
            self.assertFalse(checks["non_video_tracks_safe"]["passed"])

    def test_three_category_separation_allows_an_empty_speech_plan(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())

            result = capcut_split.build_separate_preflight(
                project_dir,
                [],
                category_ranges=[],
            )

            self.assertTrue(result.ok)
            self.assertEqual(result.report["plan"]["marked_duration_us"], 0)
            self.assertEqual(result.report["plan"]["created_track_count"], 3)
            self.assertEqual(len(result.planned_data["tracks"][2]["segments"]), 1)

    def test_separate_refuses_to_duplicate_existing_category_tracks(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            with patch.object(capcut_split, "running_capcut_processes", return_value=[]):
                capcut_split.apply_separate(project_dir, [(2_000_000, 4_000_000)])
            result = capcut_split.build_separate_preflight(project_dir, [(2_000_000, 4_000_000)])

            self.assertFalse(result.ok)
            checks = {check["name"]: check for check in result.report["checks"]}
            self.assertFalse(checks["not_already_separated"]["passed"])

    def test_restore_returns_project_to_backup_fingerprint(self):
        with tempfile.TemporaryDirectory() as temporary:
            project_dir = Path(temporary) / "draft"
            write_mirrored_project(project_dir, make_project())
            before = {
                path: path.read_bytes()
                for path in project_dir.rglob("*")
                if path.is_file()
            }
            with patch.object(capcut_split, "running_capcut_processes", return_value=[]):
                applied = capcut_split.apply_separate(project_dir, [(2_000_000, 4_000_000)])
                restored = capcut_split.restore_capcut_backup(project_dir, Path(applied["backup"]))

            after = {
                path: path.read_bytes()
                for path in project_dir.rglob("*")
                if path.is_file()
            }
            self.assertEqual(restored["timeline_fingerprint_after"], restored["timeline_fingerprint_restored"])
            self.assertEqual(
                {path.relative_to(project_dir): content for path, content in after.items()},
                {path.relative_to(project_dir): content for path, content in before.items()},
            )


if __name__ == "__main__":
    unittest.main()
