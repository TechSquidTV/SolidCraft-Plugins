#!/usr/bin/env python3
"""CSK exterior geometry against the independent manufacturer catalog dimensions."""
import math

from harness import ROOT, TMP, check, finish, package
from pathlib import Path
from headless import Headless


# Formsprag P-1352-FC p3, plus Yuki size 10; independent of the compiled catalog.
SIZES = [
    ('CSK8', 8, 22, 9),
    ('CSK10', 10, 30, 9),
    ('CSK12', 12, 32, 10),
    ('CSK15', 15, 35, 11),
    ('CSK17', 17, 40, 12),
    ('CSK20', 20, 47, 14),
    ('CSK25', 25, 52, 15),
    ('CSK30', 30, 62, 16),
    ('CSK35', 35, 72, 17),
    ('CSK40', 40, 80, 22),
]

# Keyways independently transcribed from Formsprag P-1352-FC p4 and
# MCC-P-956-FC-EN-US 11/25 pp28–29, PEAK sizes 8/12PP, Yuki size 10,
# DKC 8P-2RS and PTI sealed PP. Depths are from the bore/OD apex.
KEYS = {8: (3, .5, 2, .5), 10: (3, .6, 2, .5), 12: (4, 1.8, 2, .6), 15: (5, 1.2, 2, .6),
        17: (5, 1.2, 2, 1), 20: (6, 1.6, 3, 1.5),
        25: (8, 2, 6, 2), 30: (8, 2, 6, 2),
        35: (10, 2.4, 8, 2.5), 40: (12, 3.3, 10, 3)}
CASES = []
for sku, bore, od, width in SIZES:
    sealed_width = 9 if bore == 8 else 14 if bore == 12 else width + 5
    for suffix, sealed, keyed, outer in [('', False, False, False),
            ('-2RS', True, False, False), ('P', False, True, False),
            ('PP', False, True, True), ('P-2RS', True, True, False),
            ('PP-2RS', True, True, True)]:
        if bore == 10 and sealed or suffix == 'PP-2RS' and bore in (8,12):
            continue
        CASES.append((sku + suffix, bore, od, sealed_width if sealed else width, keyed, outer))


def choose(sku):
    """The form's choices for a listed clutch: P is an inner keyway, PP both, 2RS sealed."""
    name = sku.removeprefix('CSK').removesuffix('-2RS')
    bore = name.rstrip('P')
    closure = 'Shielded' if not sku.endswith('-2RS') else 'Sealed one side' if bore == '8' else 'Sealed'
    return {'type': 'One-way clutch', 'bore': bore, 'closure': closure,
            'keyways': {'': 'None', 'P': 'Inner', 'PP': 'Inner and outer'}[name.removeprefix(bore)]}


CUSTOM = {'type': 'One-way clutch', 'bore': 'Custom'}

with Headless() as host:
    path = package('techsquid-bearings')
    info = host.command('plugin.inspect', path=path)
    approval = info['approval']
    entries = {entry['name']: entry['input_schema'] for entry in info['manifest']['runtime']['entries']}
    fields = entries['make-bearing']['properties']
    offered = [option['const'] for option in fields['bore']['oneOf']]
    check('one form offers every clutch bore and Custom', set(entries) == {'make-bearing'}
          and {str(size[1]) for size in SIZES} | {'Custom'} <= set(offered))
    for sku, bore, od, width, keyed, outer in CASES:
        result = host.command('plugin.run', path=path, approval=approval,
                              entry='make-bearing', params=choose(sku))
        result = result.get('result', result)
        name = f'CSK clutch {sku} Outer ring'
        inner_name = f'CSK clutch {sku} Inner ring'
        bodies = {body['name']: body for body in
                  host.command('inspect.measure', summary=True)['bodies']}
        body = bodies[name]
        span = [body['bbox']['max'][axis] - body['bbox']['min'][axis]
                for axis in range(3)]
        check(f'{sku}: native mounting envelope', body['closed'] and
              all(math.isclose(a, b, abs_tol=1e-6) for a, b in zip(span, (od, od / 2 + math.sqrt((od / 2)**2 - (KEYS[bore][2] / 2)**2) if outer else od, width))))
        faces = host.command('model.faces', body=name)['faces'] + host.command('model.faces', body=inner_name)['faces']
        radii = sorted({face['cylinder']['radius'] for face in faces
                        if 'cylinder' in face})
        check(f'{sku}: catalog bore and OD', len(radii) == 4 and
              all(math.isclose(a, b, abs_tol=1e-6)
                  for a, b in zip((radii[0],radii[-1]), (bore / 2, od / 2))))
        if keyed:
            edges = host.command('model.edges', body=name)['edges'] + host.command('model.edges', body=inner_name)['edges']
            vertices = [p for edge in edges for p in (edge['start'], edge['end']) if p is not None]
            iw, depth, ow, outer_depth = KEYS[bore]
            if bore == 12 and outer:
                depth = 1.2
            slots = [(iw, bore / 2 + depth)]
            if outer:
                slots.append((ow, -(od / 2 - outer_depth)))
            for key_width, floor in slots:
                expected = [(x, floor, z) for x in (-key_width / 2, key_width / 2)
                            for z in (-width / 2, width / 2)]
                check(f'{sku}: through keyway width and floor {floor}', all(
                    any(all(math.isclose(a, b, abs_tol=1e-6) for a, b in zip(p, target))
                        for p in vertices) for target in expected))
        check(f'{sku}: two rings and two closure faces per component',
              sum(body_name.startswith(f'CSK clutch {sku} ') for body_name in bodies) == 4
              and not result['component']['reused'])
        appearance = host.command('appearance.list')['bodies']
        for side,sign in [('front',1),('back',-1)]:
            sealed = '2RS' in sku and (bore != 8 or sign > 0)
            closure_name = f"CSK clutch {sku} {'Seal' if sealed else 'Cover'} {side}"
            closure = bodies[closure_name]
            check(closure_name + ': flush annular face and appropriate appearance',
                not closure['closed'] and closure['volume_mm3'] is None
                and math.isclose(closure['bbox']['min'][2],sign*width/2,abs_tol=1e-6)
                and math.isclose(closure['bbox']['max'][2],sign*width/2,abs_tol=1e-6)
                and math.isclose(closure['area_mm2'],math.pi*(radii[2]**2-radii[1]**2),abs_tol=1e-5)
                and appearance[closure_name]['color'] == ('#404040' if sealed else '#a0a0a0'))
        # Independent exterior measurements from supplied STEP references.
        source_dimensions = {
            'CSK8':(5.72,9,.181985,.5,.363970,1),
            'CSK12-2RS':(9.105,13.295,.363970,1,.363970,1),
            'CSK15P':(11.055,15.245,.363970,1,.363970,1),
            'CSK15PP':(11.055,15.245,.363970,1,.363970,1),
            'CSK15-2RS':(11.055,15.245,.363970,1,.363970,1),
            'CSK40P':(28.515,33.495,1.273896,3.5,1.273896,3.5),
            'CSK40PP':(28.515,33.495,1.273896,3.5,1.273896,3.5),
            'CSK40-2RS':(28.515,33.495,1.273896,3.5,1.273896,3.5),
        }
        component = next(c for c in host.command('component.list')['components']
                         if c['name'] == result['component']['component'])
        spec = host.command('component.metadata',component=component['id'])['metadata']['org.techsquid.specification']
        check(sku + ': measured/estimated evidence is explicit',
              spec['exterior']['basis'] == ('measured' if sku in source_dimensions else 'estimated')
              and all(len(source['sha256']) == 64 for source in spec['exterior']['sources']))
        if sku in source_dimensions:
            ri,ro,ic,ia,oc,oa = source_dimensions[sku]
            check(sku + ': measured ring shoulders',
                all(math.isclose(a,b,abs_tol=1e-6) for a,b in zip(radii[1:3],(ri,ro))))
            for ring,edge,shoulder,radial,axial,direction in [(inner_name,bore/2,ri,ic,ia,1),(name,od/2,ro,oc,oa,-1)]:
                edges = host.command('model.edges',body=ring)['edges']
                section = [(math.hypot(p[0],p[1]),p[2]) for e in edges for p in (e['start'],e['end']) if p]
                expected = [(edge+direction*radial,sign*width/2) for sign in (-1,1)] + [(edge,sign*(width/2-axial)) for sign in (-1,1)]
                check(ring + ': measured chamfer section',all(any(
                    all(math.isclose(a,b,abs_tol=1e-5) for a,b in zip(p,target)) for p in section) for target in expected))
    rows = host.command('assembly.bom')['rows']
    check('CSK: 55 distinct unassigned specifications', len(rows) == len(CASES) and
          all(not row.get('part_number') and row['count'] == 1 for row in rows))

    for label, invalid in [('CSK50', {'bore': '50'}), ('CSK10-2RS', {'bore': '10', 'closure': 'Sealed'}),
                           ('CSK12PP-2RS', {'bore': '12', 'keyways': 'Inner and outer', 'closure': 'Sealed'})]:
        rejected = host.command('plugin.run', path=path, approval=approval, entry='make-bearing',
                                params={'type': 'One-way clutch', **invalid}, allow_error=True)
        check(label + ': unsourced combination rejected', 'error' in rejected)

with Headless() as host:
    path = package('techsquid-bearings')
    approval = host.command('plugin.inspect', path=path)['approval']
    def insert(**params):
        result = host.command('plugin.run', path=path, approval=approval,
                              entry='make-bearing', params={**choose('CSK12P'), **params})
        return result.get('result', result)
    def definition(result):
        return next(c for c in host.command('component.list')['components']
                    if c['name'] == result['component']['component'])
    default = insert()
    custom = insert(inner_keyway_depth=1.2)
    repeated = insert(inner_keyway_depth=1.2)
    component = definition(custom)
    record = host.command('component.metadata', component=component['id'])['metadata']
    spec = record['org.techsquid.specification']
    check('custom: geometry differs from reference without assigning supplier',
          spec['geometry']['inner_keyway'] == {'width': 4.0, 'depth': 1.2, 'angle_degrees': 0.0}
          and [spec['geometry'][k] for k in ('bore','diameter','width')] == [12,32,10]
          and spec['reference']['baseline']['inner_keyway']['depth'] == 1.8
          and spec['reference']['customized'] and 'Formsprag' in spec['reference']['source']['title']
          and 'purchasing' not in spec and 'purchasing_identity' not in spec
          and not record.get('part_number'))
    check('custom: reference vendor is absent from canonical design identity',
          'formsprag' not in record['org.techsquid.parts']['product'].lower())
    check('custom: identical overrides reuse; different geometry stays distinct',
          repeated['component']['reused'] and
          default['component']['component'] != custom['component']['component'])
    body = next(b for b in component['bodies'] if b.endswith('Inner ring'))
    # component.list returns body names; compare the native slot floor directly.
    edges = host.command('model.edges', body=body)['edges']
    vertices = [p for edge in edges for p in (edge['start'], edge['end']) if p is not None]
    check('custom: native slot is 1.2 mm deep through the 10 mm width', all(
        any(all(math.isclose(a, b, abs_tol=1e-6) for a, b in zip(p, target)) for p in vertices)
        for target in [(-2,7.2,-5),(2,7.2,-5),(-2,7.2,5),(2,7.2,5)]))
    rows = host.command('assembly.bom')['rows']
    check('custom: unsourced specifications count separately in BOM',
          len(rows) == 2 and sorted(row['count'] for row in rows) == [1,2]
          and all(not row.get('part_number') for row in rows))
    saved = str(Path(TMP) / 'custom-csk.sc')
    host.command('file.save_as', path=saved)
    host.command('doc.open', path=saved)
    reopened = insert(inner_keyway_depth=1.2)
    check('custom: geometry, references and reuse survive reopen',
          reopened['component']['reused'] and definition(reopened)['id'] == component['id']
          and host.command('component.metadata', component=component['id'])['metadata'] == record)
    before = host.command('document.inspect', measure=False)
    both = {'keyways':'Inner and outer'}
    for params in [{'inner_keyway_width':12}, {'inner_keyway_depth':20}, {**both, 'outer_keyway_depth':20},
                   {**both, 'inner_keyway_depth':7, 'outer_keyway_depth':2.5},
                   {'bore':'Custom', 'custom_bore':32}, {'bore':'Custom', 'custom_width':0},
                   {'closure':'invalid'}, {'keyways':'Enabled'}, {'inner_keyway':'None'}, {'size':'CSK12P'},
                   {'part_number': 'CL-12'}, {'purchase_supplier': 'Seller'}]:
        result = host.command('plugin.run', path=path, approval=approval, entry='make-bearing',
                              params={**choose('CSK12P'), **params}, allow_error=True)
        if params == {'inner_keyway_depth':20}:
            check('custom: a depth that is too deep is the field refused', 'Depth: ' in str(result), str(result)[:300])
        check('custom: invalid keyway fails without edits', 'error' in result
              and host.command('document.inspect', measure=False) == before)

with Headless() as host:
    path = package('techsquid-bearings')
    approval = host.command('plugin.inspect', path=path)['approval']
    # Typed sizes with an outer keyway alone. Independently check cylindrical radii and slot vertices.
    params = {**CUSTOM, 'custom_bore':9, 'custom_diameter':25, 'custom_width':12,
              'keyways':'Outer', 'outer_keyway_width':2, 'outer_keyway_depth':0.7}
    result = host.command('plugin.run', path=path, approval=approval, entry='make-bearing', params=params)
    result = result.get('result', result)
    component = next(c for c in host.command('component.list')['components']
                     if c['name'] == result['component']['component'])
    body = next(b for b in component['bodies'] if b.endswith('Outer ring'))
    inner = next(b for b in component['bodies'] if b.endswith('Inner ring'))
    faces = host.command('model.faces', body=body)['faces'] + host.command('model.faces',body=inner)['faces']
    radii = sorted({f['cylinder']['radius'] for f in faces if 'cylinder' in f})
    check('typed sizes: bore and OD', len(radii) == 4 and all(math.isclose(a,b,abs_tol=1e-6) for a,b in zip((radii[0],radii[-1]),[4.5,12.5])), str(radii))
    edges = host.command('model.edges', body=body)['edges']
    vertices = [p for e in edges for p in (e['start'],e['end']) if p is not None]
    check('typed sizes: outer slot follows the envelope', all(
        any(all(math.isclose(a,b,abs_tol=1e-6) for a,b in zip(p,target)) for p in vertices)
        for target in [(-1,-11.8,-6),(1,-11.8,-6),(-1,-11.8,6),(1,-11.8,6)]))
    record = host.command('component.metadata', component=component['id'])['metadata']
    spec = record['org.techsquid.specification']
    check('typed sizes: no inner keyway and no reference', spec['geometry']['inner_keyway'] is None
          and spec['geometry']['designation'] is None and spec['reference'] is None)
    saved = str(Path(TMP) / 'csk-custom-sizes.sc')
    host.command('file.save_as', path=saved)
    host.command('doc.open', path=saved)
    again = host.command('plugin.run', path=path, approval=approval, entry='make-bearing', params=params)
    again = again.get('result',again)
    check('typed sizes: the clutch survives reopen and reuses', again['component']['reused']
          and host.command('component.metadata', component=component['id'])['metadata'] == record)

with Headless() as host:
    path = package('techsquid-bearings')
    approval = host.command('plugin.inspect',path=path)['approval']
    params = {**CUSTOM, 'custom_bore':20, 'custom_diameter':47, 'custom_width':0.5, 'closure':'Sealed',
              'keyways':'Inner', 'inner_keyway_width':6, 'inner_keyway_depth':7}
    result = host.command('plugin.run',path=path,approval=approval,entry='make-bearing',params=params)
    result = result.get('result',result)
    component = next(c for c in host.command('component.list')['components'] if c['name'] == result['component']['component'])
    spec = host.command('component.metadata',component=component['id'])['metadata']['org.techsquid.specification']
    bodies = host.command('inspect.measure',summary=True)['bodies']
    check('thin custom: separate rings remain closed around a deep slot',
          len(bodies)==4 and sum(b['closed'] for b in bodies)==2)
    check('thin custom: adapted exterior records estimation and limited chamfer',
          spec['exterior']['basis']=='estimated' and spec['exterior']['adapted_for_keyways']
          and spec['exterior']['section']['inner_chamfer']['axial']==0.125)
    check('thin custom: two seals at the typed width',
          sum('Seal ' in b['name'] for b in bodies)==2 and spec['geometry']['width']==0.5
          and spec['geometry']['closure']=='lip_seals')
    again = host.command('plugin.run',path=path,approval=approval,entry='make-bearing',params=params)
    again = again.get('result',again)
    check('thin custom: detailed geometry reuses unchanged',again['component']['reused'])

    rotated = host.command('plugin.run',path=path,approval=approval,entry='make-bearing',
                           params={**choose('CSK15PP'),'inner_keyway_angle':90,'outer_keyway_angle':270})
    rotated = rotated.get('result',rotated)
    component = next(c for c in host.command('component.list')['components'] if c['name']==rotated['component']['component'])
    for label,x,half in [('Inner ring',-8.7,2.5),('Outer ring',16.9,1)]:
        body=next(b for b in component['bodies'] if b.endswith(label))
        edges=host.command('model.edges',body=body)['edges']
        vertices=[p for e in edges for p in (e['start'],e['end']) if p]
        check('clocking: '+label+' rotates independently',all(any(
            all(math.isclose(a,b,abs_tol=1e-6) for a,b in zip(p,target)) for p in vertices)
            for target in [(x,y,z) for y in (-half,half) for z in (-5.5,5.5)]))

with Headless() as host:
    path = package('techsquid-bearings')
    approval = host.command('plugin.inspect', path=path)['approval']
    for former in ('make-csk', 'make-custom-csk', 'make-csk-by-dimensions', 'make-bearing-by-dimensions'):
        retired = host.command('plugin.run', path=path, approval=approval, entry=former, params={},
                               allow_error=True).get('error', '')
        check(f'the former {former} entry is rejected', 'unknown entry' in retired, retired)
    has_plugin_tools = any(c['id'] == 'plugin.tools' for c in host.tool('list_commands', {'filter':'plugin.tools'}))

# Hosts that publish installed plugins as tools also validate the generated input schema.
if has_plugin_tools:
    with Headless(plugins_dir=Path(ROOT)/'dist') as host:
        reply = host.tool('techsquid-bearings.make-bearing', choose('CSK15PP'))
        reply = reply.get('result', reply)
        check('the generated tool builds a clutch from its choices',
              reply['component']['component'] == 'CSK clutch CSK15PP')

finish()
