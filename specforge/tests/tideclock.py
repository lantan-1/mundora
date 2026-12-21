"""Observe two legitimate solutions via public agent inputs, on a shipped package."""
import json
import sys
from pathlib import Path
from subprocess import Popen, PIPE

tool = Path(sys.argv[1]).resolve()
folder = Path(sys.argv[2]).resolve()
report = json.loads((folder/'report.json').read_text(encoding='utf8'))
assert report["chapters"][0]["imported_meshes"][0]["used_slots"] == list(range(6))
seq = 0
with Popen([tool,'agent',folder/'game.sfp'],stdin=PIPE,stdout=PIPE,
           encoding='utf8',text=True) as player:
    def ask(cmd, **kwargs):
        global seq
        seq+=1
        player.stdin.write(json.dumps(dict(id=seq,cmd=cmd,**kwargs))+'\n')
        player.stdin.flush()
        response=json.loads(player.stdout.readline())
        assert response["id"]==seq and response["ok"],(cmd,response)
        return response

    def parts(state):
        return {p["id"]:p for p in state["parts"]}

    def color(p,slot=5):
        return p["slot_overrides"][str(slot)]["rgb"]

    def visit(name):
        response=ask('goto',target=name)
        assert response['reached'],(name,response)
        return response

    def solve(first,second):
        ask('reset')
        initial=ask('inspect')
        before=parts(initial)
        for name in ('lowWest','lowEast','high'):
            assert before[name]['play_tick'] is None and color(before[name])=='234672'
        assert not initial['gates']['lock']
        first_tick=visit(first)['tick']
        first_id,second_id=('low'+k.title() for k in [first,second])
        trial=ask('goto',target=second,dry_run=True)
        assert trial['reached'] and trial['checkpoint_tick']==trial['tick']
        state=ask('inspect')
        assert state['tick']==first_tick and state['checkpoint_tick'] is None
        after=parts(state)
        assert after[first_id]['play_tick']==first_tick
        assert color(after[first_id])==('FF6824' if first=='west' else '42FFE4')
        assert after[second_id]==before[second_id]
        assert after['high']==before['high']
        check=visit(second)
        assert check['digest']==trial['digest']
        ask('wait',frames=6)
        retry=ask('retry')
        assert retry['tick']==check['checkpoint_tick']
        obs=ask('inspect')
        assert parts(obs)[first_id]['play_tick']==first_tick
        assert parts(obs)[second_id]['play_tick']==check['tick']
        assert not obs['gates']['lock']
        for name in ('keeperW','keeperE'):
            visit(name)
        strike=visit('strike')
        obs=ask('inspect')
        shot=obs['camera']['shot']
        assert shot['id']=='tideRise' and shot['duration_ticks']==180 and shot['elapsed_ticks']==0
        skip=ask('step',frames=1,keys=['W'],dry_run=True)
        assert any(e['event']=='shot_skip' for e in skip['events'])
        assert ask('inspect')['camera']['shot']==shot
        high=parts(obs)['high']
        assert high['play_tick']==strike['tick']
        assert color(high)=='FFD268' and color(high,3)=='42FFE4'
        ask('wait',frames=179)
        middle=ask('inspect')
        assert not middle['gates']['lock']
        assert middle['camera']['shot']['elapsed_ticks']==179
        assert middle['camera']['eye']!=obs['camera']['eye']
        assert 2.98<parts(middle)['high']['seconds']<2.99
        ask('wait',frames=1)
        released=ask('inspect')
        assert released['gates']['lock'] and released['camera']['shot'] is None
        assert released['task']!=obs['task']
        for name in ('harbor','giant','dawn'):
            final=visit(name)
        assert final['phase']=='won' and color(parts(ask('inspect'))['high'],2)=='20D4C6'
        events=ask('events')['events']
        return dict(first=first,first_tick=first_tick,checkpoint=retry['tick'],strike=strike['tick'],
                    open=strike['tick']+180,ticks=final['tick'],digest=final['digest'],
                    paintings=[e['target'] for e in events if e['event']=='paint'])
    try:
        hello=json.loads(player.stdout.readline())
        assert hello['ready']
        result=[solve('west','east'),solve('east','west')]
        assert result[0]['digest']!=result[1]['digest']
        print(json.dumps(dict(ok=True,solutions=result,requests=seq),indent=2))
    finally:
        if player.poll() is None:
            ask('quit')

