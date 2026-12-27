"""Contract for local-only command registration; no test/CI runs in --dry-run."""
import json
import shutil
import tempfile
import subprocess
import sys
import unittest
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]
RUNNER=ROOT/'tools/validate-local.py'

class LocalRunnerTests(unittest.TestCase):
    def test_dry_run_classifies_all_current_tests(self):
        result=subprocess.run([sys.executable,str(RUNNER),'all','--dry-run','--json'],
                              cwd=ROOT,capture_output=True,text=True,check=True)
        plan=json.loads(result.stdout)
        self.assertEqual(plan['scope'],'local-only')
        self.assertTrue(plan['steps'])
        required=set(plan['required_test_files'])
        optional=set(plan['observation_files'])
        files={p.relative_to(ROOT/'tests').as_posix()
               for group in ('data','wasm','auxiliary','browser','observations')
               for p in (ROOT/'tests'/group).rglob('*')
               if p.is_file() and p.suffix in ('.cjs','.py')
               and not set(p.relative_to(ROOT/'tests').parts)&{
                   'node_modules','test-results','playwright-report','blob-report',
                   '__pycache__','.pytest_cache'}}
        self.assertEqual(required|optional,files)
        self.assertFalse(required&optional)
        self.assertIn('wasm/treatment-routes.cjs',required)
        self.assertEqual(sum(s['group']=='wasm' and 'tests/wasm/treatment-routes.cjs' in s['argv'] for s in plan['steps']),1)
        step=next(s for s in plan['steps'] if s['group']=='wasm' and 'tests/wasm/treatment-routes.cjs' in s['argv'])
        self.assertIn('--expect-fixed',step['argv'])
        self.assertTrue(any(s['group']=='legacy' for s in plan['steps']))
        self.assertTrue(any(s['group']=='build' for s in plan['steps']))
        for step in plan['steps']:
            self.assertNotIn(step['argv'][0],['gh','git','curl','wget'])
            self.assertNotIn('npx',step['argv'])

    def test_data_uses_real_generator_and_release_is_separate(self):
        def plan(group):
            return json.loads(subprocess.check_output(
                [sys.executable,str(RUNNER),group,'--dry-run','--json'],cwd=ROOT,text=True))['steps']
        data=plan('data')
        release=plan('release-data')
        self.assertTrue(any(s['argv'][-2:]==['tools/verify-generated-local.py','specialties'] for s in data))
        self.assertFalse(any('--release-baseline' in s['argv'] for s in data))
        self.assertTrue(any('--release-baseline' in s['argv'] for s in release))

    def test_focused_browser_uses_only_browser_steps(self):
        p=subprocess.run([sys.executable,str(RUNNER),'browser','--dry-run','--json'],
                         cwd=ROOT,capture_output=True,text=True,check=True)
        self.assertEqual({s['group'] for s in json.loads(p.stdout)['steps']},{'browser'})

    def fixture_plan(self, manifest, files):
        # Exercise the actual runner in an isolated project, never modifying
        # the current checkout or installing any dependency.
        with tempfile.TemporaryDirectory() as directory:
            project=Path(directory)
            (project/'tools').mkdir()
            (project/'tests').mkdir()
            runner=project/'tools/validate-local.py'
            shutil.copy2(RUNNER,runner)
            (project/'tests/local-suites.json').write_text(json.dumps(manifest))
            for name in files:
                path=project/'tests'/name
                path.parent.mkdir(parents=True,exist_ok=True)
                path.touch()
            return subprocess.run(
                [sys.executable,str(runner),'all','--dry-run','--json'],
                cwd=project,capture_output=True,text=True)

    def nested_manifest(self):
        return {
            'data':[], 'wasm':[['wasm/smoke.cjs','--exact']],
            'auxiliary':[], 'browser':[],
            'observations':[['observations/nested/bench.cjs']],
        }

    def test_nested_tests_and_excluded_dependencies_are_planned(self):
        manifest=self.nested_manifest()
        result=self.fixture_plan(manifest,[
            'wasm/smoke.cjs','observations/nested/bench.cjs',
            'support/helper.cjs','legacy/tests/legacy.cjs',
            'node_modules/dep/index.cjs','browser/test-results/result.cjs',
            'data/__pycache__/cache.py',
        ])
        self.assertEqual(result.returncode,0,result.stderr)
        plan=json.loads(result.stdout)
        self.assertEqual(plan['required_test_files'],['wasm/smoke.cjs'])
        self.assertEqual(plan['observation_files'],['observations/nested/bench.cjs'])
        self.assertEqual([s['argv'] for s in plan['steps'] if s['group']=='wasm'],
                         [['node','tests/wasm/smoke.cjs','--exact']])

    def test_nested_unregistered_tests_fail_explicitly(self):
        for unregistered in ('browser/deep/regression.py','new-group/check.cjs','forgotten.cjs'):
            with self.subTest(path=unregistered):
                result=self.fixture_plan(self.nested_manifest(),[
                    'wasm/smoke.cjs','observations/nested/bench.cjs',unregistered])
                self.assertNotEqual(result.returncode,0)
                self.assertIn('Unclassified:',result.stderr)
                self.assertIn(unregistered,result.stderr)

    def test_missing_nested_test_is_not_silently_omitted(self):
        result=self.fixture_plan(self.nested_manifest(),['observations/nested/bench.cjs'])
        self.assertNotEqual(result.returncode,0)
        self.assertIn('missing:',result.stderr)
        self.assertIn('wasm/smoke.cjs',result.stderr)

    def test_manifest_refuses_wrong_groups_and_unsafe_paths(self):
        for name in ('browser/smoke.cjs','../smoke.cjs','wasm/../smoke.cjs',
                     '/wasm/smoke.cjs','wasm//smoke.cjs','smoke.cjs',
                     'wasm/node_modules/dep.cjs','wasm\\smoke.cjs'):
            with self.subTest(name=name):
                manifest=self.nested_manifest()
                manifest['wasm']=[[name]]
                result=self.fixture_plan(manifest,['observations/nested/bench.cjs'])
                self.assertNotEqual(result.returncode,0)
                self.assertIn('Invalid test path in wasm:',result.stderr)

    def test_duplicate_nested_test_rejected(self):
        manifest=self.nested_manifest()
        manifest['wasm'].append(['wasm/smoke.cjs'])
        result=self.fixture_plan(manifest,['wasm/smoke.cjs','observations/nested/bench.cjs'])
        self.assertNotEqual(result.returncode,0)
        self.assertIn('Duplicate test classification:',result.stderr)

if __name__=='__main__': unittest.main()
