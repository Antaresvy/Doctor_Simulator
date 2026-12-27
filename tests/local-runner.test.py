"""Contract for local-only command registration; no test/CI runs in --dry-run."""
import json
import subprocess
import sys
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[1]
RUNNER=ROOT/'tools/validate-local.py'

class LocalRunnerTests(unittest.TestCase):
    def test_dry_run_classifies_all_current_root_tests(self):
        result=subprocess.run([sys.executable,str(RUNNER),'all','--dry-run','--json'],
                              cwd=ROOT,capture_output=True,text=True,check=True)
        plan=json.loads(result.stdout)
        self.assertEqual(plan['scope'],'local-only')
        self.assertTrue(plan['steps'])
        required=set(plan['required_test_files'])
        optional=set(plan['observation_files'])
        files={p.name for p in (ROOT/'tests').iterdir() if p.suffix in ('.cjs','.py')}
        self.assertEqual(required|optional,files)
        self.assertFalse(required&optional)
        self.assertIn('treatment-routes.cjs',required)
        self.assertEqual(sum(s['group']=='wasm' and 'tests/treatment-routes.cjs' in s['argv'] for s in plan['steps']),1)
        step=next(s for s in plan['steps'] if s['group']=='wasm' and 'tests/treatment-routes.cjs' in s['argv'])
        self.assertIn('--expect-fixed',step['argv'])
        self.assertTrue(any(s['group']=='legacy' for s in plan['steps']))
        self.assertTrue(any(s['group']=='build' for s in plan['steps']))
        for step in plan['steps']:
            self.assertNotIn(step['argv'][0],['gh','git','curl','wget'])
            self.assertNotIn('npx',step['argv'])

    def test_focused_browser_uses_only_browser_steps(self):
        p=subprocess.run([sys.executable,str(RUNNER),'browser','--dry-run','--json'],
                         cwd=ROOT,capture_output=True,text=True,check=True)
        self.assertEqual({s['group'] for s in json.loads(p.stdout)['steps']},{'browser'})

if __name__=='__main__': unittest.main()
