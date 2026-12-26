import json
from pathlib import Path
import tempfile
import tomllib
import unittest
from unittest.mock import patch
import recall
import setup_hook


class Tests(unittest.TestCase):
    event = {"hook_event_name": "UserPromptSubmit", "prompt": "NFS 挂载失败"}

    @patch("recall.query")
    def test_submit(self, query):
        query.return_value = {"matches": [{"id": "a", "content": "检查挂载点"}]*3}
        data = recall.recall(self.event, None, recall.DEFAULTS)["hookSpecificOutput"]
        query.assert_called_once_with(None, self.event["prompt"], recall.DEFAULTS)
        self.assertEqual(data["hookEventName"], "UserPromptSubmit")
        self.assertEqual(data["additionalContext"].count("检查挂载点"), 1)

    @patch("recall.query")
    def test_skip(self, query):
        for change in [dict(prompt=""), dict(prompt="[no-hmr] task"), dict(agent_id="sub"),
                       dict(prompt="token=secret"), dict(hook_event_name="Stop")]:
            self.assertFalse(recall.recall({**self.event, **change}, None, recall.DEFAULTS))
        query.assert_not_called()

    @patch("recall.query")
    def test_empty(self, query):
        for result in [{}, {"matches": [{"content": "token=secret"}]},
                       {"insufficient_evidence": True, "matches": [{"content": "stale"}]}]:
            query.return_value = result
            self.assertFalse(recall.recall(self.event, None, recall.DEFAULTS))

    def test_install(self):
        with tempfile.TemporaryDirectory() as temp:
            home = Path(temp)
            cfg, hooks = home / "config.toml", home / "hooks.json"
            cfg.write_text("# keep\nmodel='local'\n")
            prior = {"hooks": [{"type": "command", "command": "prior"}]}
            hooks.write_text(json.dumps({"hooks": {recall.EVENT: [prior]}}))
            for _ in range(2):
                setup_hook.install(home, "python.exe")
            self.assertTrue(tomllib.loads(cfg.read_text())["features"]["hooks"])
            self.assertIn("# keep", cfg.read_text())
            self.assertEqual(len(json.loads(hooks.read_bytes())["hooks"][recall.EVENT]), 2)
            setup_hook.install(home, "python.exe", True)
            self.assertEqual(json.loads(hooks.read_bytes())["hooks"][recall.EVENT], [prior])

    def test_failure(self):
        with patch("recall.sys.stdin") as stream, patch("builtins.print") as output, \
                patch("recall.query", side_effect=TimeoutError), \
                patch("recall.Path.read_bytes", return_value=b"{}"):
            stream.buffer.read.return_value = json.dumps(self.event).encode()
            recall.main()
            output.assert_called_once_with("{}")

    def test_active_connector_https(self):
        from unittest.mock import Mock
        from uuid import uuid4
        with tempfile.TemporaryDirectory() as temp, patch("recall.http.client.HTTPSConnection") as https, \
                patch("recall.ssl.create_default_context"), patch("site.addsitedir"), \
                patch.dict("sys.modules", {"win32crypt": Mock(CryptUnprotectData=lambda *args: (None, b"fixture"))}):
            home = Path(temp)
            root = home / "runtime/hmr"
            for _ in range(2):
                run = root / uuid4().hex
                run.mkdir(parents=True)
                (root / "active.json").write_text(json.dumps({"runtime": str(run)}))
                (run / "key.dpapi").write_bytes(b"fixture")
                space = str(uuid4())
                (run / "connection.json").write_text(json.dumps(dict(server="https://example.invalid:9443", space=space)))
                client = https.return_value
                client.getresponse.return_value.status = 200
                client.getresponse.return_value.read.return_value = b'{"matches":[]}'
                recall.query(home, "NFS", recall.DEFAULTS)
                method, path, body, headers = client.request.call_args.args
                self.assertEqual((method, path), ("POST", "/api/v1/query"))
                self.assertEqual(json.loads(body)["space_id"], space)
                self.assertEqual(headers["X-API-Key"], b"fixture")
                self.assertNotIn("fixture", body)
            self.assertEqual(client.request.call_count, 2)
