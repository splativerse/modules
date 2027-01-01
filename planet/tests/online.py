"""Exercise the producer and cache without running a network."""
from pathlib import Path
import fcntl
import hashlib
import importlib.util
import json
import os
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("producer", Path(__file__).parents[1]/"tools/online.py")
producer = importlib.util.module_from_spec(spec)
spec.loader.exec_module(producer)


class Predictions(unittest.TestCase):
    def test_priority(self):
        original = dict(local="a", neighbor="b", **{"global": "x"})
        self.assertTrue(producer.wanted(dict(local="b"), original, "neighbor"))
        self.assertFalse(producer.wanted(dict(local="c", neighbor="b"), original, "neighbor"))
        self.assertFalse(producer.wanted(dict(local="c"), original, "local"))
        self.assertTrue(producer.wanted(dict(original, local="b"), original, "global"))
        self.assertFalse(producer.wanted({"global":"y"}, original, "global"))

    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name) / ("cpu-" + "a"*20)
        self.folder.mkdir()
        env = patch.dict(os.environ, SPLATIVERSE_TERRAIN_CACHE_MIB="8192",
                         SPLATIVERSE_TERRAIN_FREE_MIB="0", SPLATIVERSE_TERRAIN_LOW_PERCENT="80")
        env.start()
        self.addCleanup(env.stop)
        self.request = {"global": "0"*64, "local": "1"*64, "neighbor": "2"*64,
                        "localGuides": [[0, 0, 1]], "neighborGuides": [[1, 0, 0]],
                        "height": {"terrain": "7/planet/1/coast/geologic-v1",
                                   "recipe": {"landSeed": 123}}}
        self.jobs = []
        self.visit("first")

    def visit(self, token):
        self.request["requestId"] = token
        (self.folder / "request.json").write_text(json.dumps(self.request))

    def status(self):
        return json.loads((self.folder / "status.json").read_text())

    def produce(self, root, session, cache, req, stage, stopped):
        self.jobs.append(stage)
        status = self.status()
        self.assertEqual((status["state"], status["stage"]), ("preparing", stage))
        axes = {"local": [[1,0,0],[0,1,0],[0,0,1]],
                "neighbor": [[0,0,-1],[0,1,0],[1,0,0]],
                "side": [[-1,0,0],[0,1,0],[0,0,-1]],
                "diagonal": [[0,0,1],[0,1,0],[-1,0,0]]}.get(stage)
        meta = dict(version=1, seed=123, terrainId="coast", axes=axes,
                    modelSha256="a"*64, shelfPct=20 if axes else 0)
        data = json.dumps(meta).encode() + b"\n" + bytes(4*(12*128**2 + (2*1024**2 if axes else 0)))
        path = cache / "new.survey"
        path.write_bytes(data + hashlib.sha256(data).digest())
        return producer.publish(cache, req, stage, path)

    def serve(self, ticks=4, step=None, generate=None):
        self.jobs.clear()
        tick = 0

        def stopped(timeout):
            nonlocal tick
            if timeout:
                if step:
                    step(tick)
                tick += 1
            return tick > ticks

        with patch.object(producer, "produce", generate or self.produce):
            producer.serve(self.folder, self.folder, self.folder, stopped)

    def test_publish_resume_repair(self):
        self.serve()
        self.assertEqual(self.jobs, ["global", "local", "neighbor"])
        self.assertEqual(self.status()["state"], "ready")
        self.serve()
        self.assertEqual(self.jobs, [])
        self.assertEqual({r["origin"] for r in self.status()["results"].values()}, {"cached"})
        index = self.folder / self.request["local"]
        digest = index.read_text()

        def damage(tick):
            if tick == 1:
                index.write_text((self.folder / self.request["neighbor"]).read_text())
                self.visit("swapped")
            if tick == 3:
                self.assertEqual(index.read_text(), digest)
                (self.folder / (digest+".survey")).write_bytes(b"incomplete")
                self.visit("truncated")

        self.serve(6, step=damage)
        self.assertEqual(self.jobs, ["local", "local"])
        self.assertEqual(self.status()["results"]["local"], dict(origin="published", digest=digest))

    def test_storage_pressure_does_not_restart_inference(self):
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_CACHE_MIB="10"):
            self.serve()
            self.assertEqual(self.jobs, [])
            self.assertEqual(self.status()["state"], "deferred")
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_FREE_MIB="999999999"):
            self.serve()
            self.assertEqual(self.jobs, [])
            self.assertEqual(self.status()["state"], "deferred")

    def test_cache_configuration_and_overrides(self):
        root = self.folder.parent
        api = producer.store.command
        for var, _, _ in producer.store.SETTINGS.values():
            os.environ.pop(var, None)
        mib = producer.store.MIB
        self.assertEqual(producer.store.limits(root), (8192*mib, 20480*mib, 80))
        def prop(*args):
            return api(root, *args)["details"]["property"]
        default = dict(key="cache.limit", value="8192MiB", saved=None, source="default", scope="cache")
        self.assertEqual(prop("get", "limit"), default)
        self.assertFalse((root / ".limits.json").exists())
        saved = prop("set", "limit", "2GiB")
        self.assertEqual(saved, dict(default, value="2048MiB", saved="2048MiB", source="saved"))
        self.assertEqual(prop("get", "limit"), saved)
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_CACHE_MIB="128"):
            self.assertEqual(prop("get", "limit"), dict(saved, source="environment", value="128MiB"))
        for bad in [("get",), ("get", "other"), ("get", "limit", "1"), ("unset",), ("unset", "limit", "extra")]:
            with self.assertRaises(ValueError):
                api(root, *bad)
        self.assertEqual(prop("get", "limit"), saved)
        self.assertEqual(prop("unset", "limit"), default)
        api(root, "set", "limit", "2GiB", "reserve", "512MiB", "target", "65%")
        self.assertEqual(producer.store.limits(root), (2048*mib, 512*mib, 65))
        for args in [("limit", "0"), ("limit", "1", "limit", "2"), ("reserve", "-1"),
                     ("reserve", "2", "target", "100"), ("bad", "1"), ("target",), ("limit", "1TB")]:
            with self.assertRaises(ValueError):
                api(root, "set", *args)
        self.assertEqual(producer.store.limits(root), (2048*mib, 512*mib, 65))
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_FREE_MIB="1024"):
            report = api(root, "config")
            self.assertIn("overrides saved 512 MiB", report["summary"])
            self.assertEqual(report["details"]["reserveBytes"], 1024*mib)
        api(root, "reset", "limit")
        self.assertEqual(producer.store.limits(root), (8192*mib, 512*mib, 65))
        (root / ".limits.json").write_text('{"limit":false}')
        with self.assertRaisesRegex(ValueError, "cache reset"):
            producer.store.trim(root, manual=True)
        api(root, "reset")
        self.assertEqual(producer.store.limits(root), (8192*mib, 20480*mib, 80))

    def test_reconsider_deferred_visit_on_budget_change(self):
        root = self.folder.parent
        del os.environ["SPLATIVERSE_TERRAIN_CACHE_MIB"]
        api = producer.store.command
        api(root, "set", "limit", "10")
        def raise_limit(tick):
            if tick == 3:
                self.assertEqual(self.status()["state"], "deferred")
                self.assertEqual(self.jobs, [])
                api(root, "set", "limit", "128MiB")
        self.serve(9, step=raise_limit)
        self.assertEqual(self.jobs, ["global", "local", "neighbor"])
        self.assertEqual(self.status()["state"], "ready")

    def test_damage_history_and_paired_eviction(self):
        self.serve()
        root = self.folder.parent
        api = producer.store.command
        self.assertEqual(api(root, "verify")["details"]["damaged"], 0)
        index = self.folder / self.request["local"]
        digest = index.read_text()
        raw = self.folder / "fields"
        raw.mkdir()
        manifest = raw / ("b"*64 + ".json")
        manifest.write_text("{}")
        data = manifest.with_suffix(".f32")
        data.write_bytes(b"short")
        index.write_text("broken")
        audit = api(root, "verify")["details"]
        self.assertEqual(audit["damaged"], 2)
        self.serve()
        self.assertEqual(self.jobs, ["local"])
        self.assertEqual(index.read_text(), digest)
        again = api(root, "status")["details"]
        self.assertEqual(again["counts"]["damage"], 3)
        self.assertEqual(again["counts"]["repairs"], 1)
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_CACHE_MIB="1"):
            api(root, "prune")
        self.assertFalse(manifest.exists() or data.exists())
        self.assertFalse(index.exists() or (self.folder / (digest+".survey")).exists())

    def test_live_saved_and_explicit_pins(self):
        self.serve()
        root = self.folder.parent
        api = producer.store.command
        local = (self.folder / self.request["local"]).read_text()
        other = (self.folder / self.request["neighbor"]).read_text()
        live = root / ".live" / ("7"*32)
        live.mkdir(parents=True)
        (live / local).touch()
        saved = root / ".saved" / ("4"*64)
        saved.parent.mkdir()
        saved.write_text(other)
        api(root, "pin", local)
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_CACHE_MIB="2"):
            with producer.store.locked(live / "owner"):
                api(root, "unpin", local)
                report = api(root, "prune")
                self.assertGreater(report["details"]["pinnedBytes"], 17*1024**2)
                self.assertIn("above target", report["summary"])
                self.assertIn("Storage pressure remains", report["summary"])
                self.assertTrue((self.folder / self.request["local"]).exists())
            api(root, "prune")
            self.assertFalse((self.folder / self.request["local"]).exists())
            self.assertTrue((self.folder / self.request["neighbor"]).exists())
            self.assertFalse(live.exists())
            api(root, "pin", other)
            saved.unlink()
            self.assertEqual(api(root, "prune")["details"]["releasedBytes"], 0)
            api(root, "unpin", other)
            self.assertGreater(api(root, "prune")["details"]["releasedBytes"], 0)

    def test_mosaic_checkpoint_protects_all_members(self):
        self.request.update(side="3"*64, sideGuides=[[0,0,-1]],
                            diagonal="4"*64, diagonalGuides=[[-1,0,0]])
        self.visit("corner")
        stages = ["local", "neighbor", "side", "diagonal"]
        self.serve(6)
        self.assertEqual(self.jobs, ["global", *stages])
        self.serve(6)
        self.assertEqual(self.jobs, [])
        root = self.folder.parent
        members = [(self.folder / self.request[k]).read_text() for k in stages]
        saved = root / ".saved" / ("4"*64)
        saved.parent.mkdir()
        saved.write_text("/".join(members))
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_CACHE_MIB="2"):
            producer.store.command(root, "prune")
            self.assertTrue(all((self.folder / (d + ".survey")).exists() for d in members))
            saved.write_text(members[0] + "/bad")
            with self.assertRaisesRegex(ValueError, "Eviction suspended"):
                producer.store.command(root, "prune")
            saved.write_text(members[1])
            producer.store.command(root, "prune")
            self.assertFalse((self.folder / (members[0] + ".survey")).exists())
            self.assertTrue((self.folder / (members[1] + ".survey")).exists())

    def test_eviction_order_across_generations(self):
        root = self.folder.parent
        old = root / ("cpu-" + "b"*20)
        gpu = root / ("gpu-" + "0"*20)
        for space in (old, self.folder, gpu):
            space.mkdir(exist_ok=True)
            (space / ".used").touch()
        os.utime(old / ".used", (1, 1))
        def add(folder, name, when):
            path = folder / (name*64 + ".survey")
            with path.open("wb") as f:
                f.truncate(1024**2)
            os.utime(path, (when, when))
            return path
        stale = add(old, "d", 10)
        prefetch = add(self.folder, "e", 20)
        producer.store.note_access(self.folder, prefetch.stem, "neighbor", True)
        cold = add(gpu, "c", 1)
        hot = add(self.folder, "f", 2)
        untouched = self.folder / "user.txt"
        untouched.touch()
        alias = self.folder / ("8"*64 + ".survey")
        alias.symlink_to(untouched)
        with patch.dict(os.environ, SPLATIVERSE_TERRAIN_CACHE_MIB="2", SPLATIVERSE_TERRAIN_LOW_PERCENT="80"):
            self.assertTrue(producer.store.trim(root)[0])
        self.assertTrue(hot.exists() and untouched.exists() and alias.is_symlink())
        self.assertFalse(stale.exists() or prefetch.exists() or cold.exists())
        events = producer.store.history(root)["recent"]
        self.assertEqual([row[2] for row in events], [prefetch.stem, stale.stem, cold.stem])

    def test_missing_pinned_survey_and_invalid_history(self):
        root = self.folder.parent
        saved = root / ".saved"
        saved.mkdir()
        (saved / ("a"*64)).write_text("b"*64)
        (root / ".history.json").write_text("{")
        audit = producer.store.command(root, "verify")["details"]
        self.assertEqual(audit["damaged"], 1)
        self.assertEqual(audit["counts"]["damage"], 2)
        self.assertEqual(audit["examples"], ["missing/" + "b"*64])
        (root / ".history.json").write_text('{"counts":{"damage":"bad"},"recent":[]}')
        self.assertEqual(producer.store.history(root)["counts"], {"damage": 1})

    def test_hits_do_not_wait_for_other_terminal(self):
        self.serve()
        with (self.folder.parent / "producer.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.visit("reader")
            self.serve()
        self.assertEqual(self.status()["state"], "ready")
        self.assertEqual(self.status()["requestId"], "reader")
        self.assertEqual(self.jobs, [])

    def test_retry_requires_a_new_visit(self):
        def flaky(*args):
            if not self.jobs:
                self.jobs.append("failed")
                raise RuntimeError("unavailable")
            return self.produce(*args)

        def retry(tick):
            if tick == 6:
                self.assertEqual(self.status()["state"], "failed")
                self.assertEqual(self.status()["error"], "unavailable")
                self.assertEqual(self.jobs, ["failed"])
                self.visit("retry")

        self.serve(10, retry, flaky)
        self.assertEqual(self.jobs, ["failed", "global", "local", "neighbor"])
        self.assertEqual(self.status()["requestId"], "retry")

    def test_busy_and_rapid_travel(self):
        with (self.folder.parent / "producer.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)

            def travel(tick):
                if tick == 1:
                    self.assertEqual(self.status()["state"], "waiting")
                    self.request["local"] = "3"*64
                    self.visit("B")
                if tick == 2:
                    self.assertEqual(self.status()["requestId"], "B")
                    self.request["local"] = "1"*64
                    self.visit("A")
                    fcntl.flock(lock, fcntl.LOCK_UN)

            self.serve(7, step=travel)
        self.assertEqual(self.jobs, ["global", "local", "neighbor"])
        self.assertEqual(self.status()["requestId"], "A")
        self.assertFalse((self.folder / ("3"*64)).exists())


if __name__ == "__main__":
    unittest.main()
