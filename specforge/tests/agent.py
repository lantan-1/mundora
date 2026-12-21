"""Test an installed CLI against the exact input tape shipped by build."""
from pathlib import Path
import json, subprocess, sys

exe,folder=map(lambda name:Path(name).resolve(),sys.argv[1:3])
report=json.loads((folder/'report.json').read_text('utf-8'))
jsonl=lambda filename:[json.loads(row) for row in (folder/filename).read_text('utf-8').splitlines()]
inputs=jsonl('inputs.jsonl')
events=jsonl('events.jsonl')
player=subprocess.Popen([exe,'agent',folder/'game.sfp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE)
seq=0

def receive():
    line=player.stdout.readline()
    if not line: raise AssertionError(f'Agent exited early at request {seq}')
    return json.loads(line)

def send(cmd,success=True,**fields):
    global seq
    seq += 1
    data=dict(id=seq,cmd=cmd,**fields)
    player.stdin.write((json.dumps(data,ensure_ascii=False)+'\n').encode())
    player.stdin.flush()
    result=receive()
    assert result['id']==seq and result['ok']==success,(data,result)
    return result

try:
    hello=receive()
    assert hello['ready'] and hello['protocol']==2 and hello['tick']==0
    assert hello['content_id']==report['content_id']
    baseline=hello['digest']
    send('step',keys=['not-a-key'],success=False)
    send('step',keys=['w'],frames=41,dryrun=True,success=False)
    send('chapter',chapter=len(report['chapters'])+1,success=False)
    player.stdin.write(b'a'*10000+b'\n\xff\nstate\n')
    player.stdin.flush()
    assert all(receive()['ok']==False for _ in range(2))
    assert receive()['digest']==baseline
    candidate=send('step',keys=['W','shift'],frames=5,dry_run=True)
    assert candidate['dry_run'] and candidate['tick']>0 and send('state')['digest']==baseline
    summary=[]
    for chapter,reference in enumerate(report['chapters'],1):
        first=send('chapter',chapter=chapter)
        assert first['chapter']==chapter and first['tape_ticks']==reference['ticks']
        assert first['tick']==0 and first['chapter_count']==len(report['chapters'])
        if not reference['ticks']:
            send('run',success=False)
            continue
        trial=send('run',dry_run=True)
        assert trial['phase']=='won' and trial['digest']==reference['digest']
        assert send('state')['digest']==first['digest'] and send('state')['checkpoint_tick'] is None
        tick=0
        for row in inputs:
            if row['chapter']!=chapter: continue
            assert row['first_tick']==tick+1
            result=send('input',**{key:row[key] for key in ['frames','buttons','dx','dy']})
            tick+=row['frames']
            assert result['tick']==tick
        recorded=[e['data'] for e in events if e['chapter']==chapter]
        actual=send('events')
        assert actual['events']==recorded and actual['event_cursor']==len(recorded)
        assert send('events',**{'from':len(recorded)})['events']==[]
        assert result['phase']=='won' and tick==reference['ticks']
        assert reference['digest']==result['digest']==send('replay',tick=tick)['digest']
        summary.append(dict(chapter=chapter,ticks=tick,digest=result['digest'],events=len(recorded)))
    if len(sys.argv)>3:
        destination=Path(sys.argv[3])
        send('chapter',chapter=1)
        result=send('snapshot',width=641,height=361,clean=True,path=str(destination))
        assert destination.read_bytes().startswith(b'\x89PNG') and result['image']['width']==641
        assert result['image']['luma_levels']>=16
        send('snapshot',path=str(destination),success=False)
    assert send('quit')['closed']
    assert player.wait(timeout=10)==0
    print(json.dumps(dict(ok=True,requests=seq,chapters=summary,
                          all_input_records=len(inputs),all_events=len(events)),indent=2))
finally:
    if player.poll() is None:
        player.terminate()
        player.wait(timeout=10)
