"""Exercise the actual first-launch tour and its persistence in the Linux WebView."""
from pathlib import Path
from tempfile import TemporaryDirectory
from .native import Desktop


def verify(d):
    state = d.js("""
        const r = guideTarget.getBoundingClientRect(), c=byId('guide-card').getBoundingClientRect();
        const ring=byId('guide-ring').getBoundingClientRect();
        return {step:guideIndex, target:guideTarget.id || guideTarget.className,
          viewport:[innerWidth,innerHeight], bounds:[r.left,r.top,r.width,r.height],
          visible:guideDialog.open && r.width>0 && r.height>0 && r.bottom>0 && r.top<innerHeight,
          card:c.top>=0 && c.left>=0 && c.bottom<=innerHeight && c.right<=innerWidth,
          anchored:Math.abs(ring.top-Math.max(0,r.top-4))<2,
          separate:c.bottom<=r.top || c.top>=r.bottom || c.right<=r.left || c.left>=r.right}
    """)
    assert all(state[k] for k in ('visible','card','anchored','separate')), state


def run(profile):
    with Desktop(profile,keep_guide=True) as d:
        d.wait("guideDialog.open && guideIndex===0")
        assert d.js("return !keywords.length && !results && byId('results-empty').getClientRects().length > 0")
        verify(d)
        d.js("byId('guide-next').click();byId('guide-back').click()")
        assert d.js("return guideIndex===0 && byId('guide-back').disabled")
        d.js("byId('guide-next').click()")
        d.request(d.session+'/execute/async',{'script':'guideWrites.then(arguments[arguments.length-1])','args':[]})
    with Desktop(profile,keep_guide=True) as d:
        d.wait("guideDialog.open && guideIndex===1")
        d.request(d.session+'/window/rect',{'width':640,'height':700})
        d.wait("innerWidth<=670 && splitter.offsetHeight===0")
        count=d.js("return guideSteps.length")
        for step in range(1,count):
            d.wait(f'guideIndex==={step}')
            d.js('placeGuide()')
            verify(d)
            d.js("byId('guide-next').click()")
        d.wait("!guideDialog.open")
        d.request(d.session+'/execute/async',{'script':'guideWrites.then(arguments[arguments.length-1])','args':[]})
    with Desktop(profile,keep_guide=True) as d:
        assert not d.js('return guideDialog.open')
        d.js("byId('open-settings').click();byId('replay-guide').click()")
        d.wait("guideDialog.open && guideIndex===0")
        d.js("byId('guide-skip').click()")
        d.wait("!guideDialog.open && settingsDialog.open")
        d.js("settingsDialog.close()")


if __name__=='__main__':
    with TemporaryDirectory() as tmp: run(Path(tmp))
    with TemporaryDirectory() as tmp:
        with Desktop(Path(tmp),keep_guide=True) as d:
            d.wait("guideDialog.open")
            d.js("byId('guide-skip').click()")
            d.request(d.session+'/execute/async',{'script':'guideWrites.then(arguments[arguments.length-1])','args':[]})
        with Desktop(Path(tmp),keep_guide=True) as d:
            assert not d.js("return guideDialog.open")
    print('Passed first launch, back, resume, narrow layout, finish, replay, skip and restart.')
