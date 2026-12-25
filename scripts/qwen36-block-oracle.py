#!/usr/bin/env python3
"""Independent full first-block Qwen3.6 FP64 oracle with real embedding input rows."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import runpy

from gguf import GGUFReader
import numpy as np

ROOT = Path(__file__).parent
MIXER = runpy.run_path(str(ROOT / 'qwen36-operators-oracle.py'))
SOURCE = MIXER['SOURCE']
FETCH, VERIFY, MATRIX = (SOURCE[x] for x in ('fetch', 'verify', 'matrix'))
RMS, RECURRENCE, SILU, SIGMOID = (MIXER[x] for x in ('rms','recurrent','silu','sigmoid'))
EMBEDDING_CASES = [('The', '\u0120capital', '\u0120of'), ('Code', '\u0120works')]
SHARED = [('ffn_gate_shexp.weight', 0, 512), ('ffn_up_shexp.weight', 0, 512),
          ('ffn_down_shexp.weight', 0, 2048), ('ffn_gate_inp_shexp.weight', 0, 1)]
ROUTED = [('ffn_gate_exps.weight',512), ('ffn_up_exps.weight',512), ('ffn_down_exps.weight',2048)]
PINS = {
    ('blk.0.attn_norm.weight', 0): 'f452e90d3bc696497fce0aee0233ce7d3f7dfa4dbfc2ebcc992d426a5df9e4ee',
    ('blk.0.ffn_down_exps.weight', 22528): 'e4341def958f8cbfa479d7da48c7c40f5cc6a562c8fdd1906d07e3f29f5cee38',
    ('blk.0.ffn_down_exps.weight', 26624): 'd10382f7b33884d99e81e52c63a07bcdf1f2a123aac6f3d4980642f3bea034ba',
    ('blk.0.ffn_down_exps.weight', 49152): '49da66e422423ca821ca82a1362d0ccc5a3b89d489b5853d5c7b5e83ba41234e',
    ('blk.0.ffn_down_exps.weight', 61440): '19767cb1af3b9432978ce7aee12a8a02ae9a3fde6be685f1def9eba019606b82',
    ('blk.0.ffn_down_exps.weight', 63488): 'e2298e572d133a966e243de9542fd8f487688d769f203ac84a7e0cb92b0dda27',
    ('blk.0.ffn_down_exps.weight', 88064): 'a12cbfe8212d920ed758e3a38c553da6c6f638204009ebc70487948394941c6a',
    ('blk.0.ffn_down_exps.weight', 112640): 'ccc00029c63fb9758ff9393789e5a5f1121680a49c728fecd5866e843d0f045b',
    ('blk.0.ffn_down_exps.weight', 114688): '3a4e31ad939cda00e20bb4107c51bf633c4c92ce9a5dc7ab60394c93372121dd',
    ('blk.0.ffn_down_exps.weight', 116736): 'fb22753b2d3f923475dd7b7b426da48cf2d6db27fce37a50c6ddce72c02f932f',
    ('blk.0.ffn_down_exps.weight', 143360): '5c2a5626ce904e1bc491f2034bc54d71f691a58f8154723805f943ceeaf96058',
    ('blk.0.ffn_down_exps.weight', 163840): '97bca62ed05bd7dd66a8abe417bb9933ab7f80a6c0292a08365cc85a31f0eb5f',
    ('blk.0.ffn_down_exps.weight', 188416): '2033f9745bcef46c79db4ba1cc71f131082ea72933b0190a3d0b50fec306c448',
    ('blk.0.ffn_down_exps.weight', 196608): '52f5811b656ff39e8c137184258d0a4f37e27ae16637222dba044db9de73620c',
    ('blk.0.ffn_down_exps.weight', 217088): '7c59adad32369a719c95ecb9a65cda0a7f37aa306977b8abab5ab29d2a40c3af',
    ('blk.0.ffn_down_exps.weight', 219136): 'cc718e675667333935e9cfe785045f9dd1a48bfcc1e98a385f2e212c727ddc44',
    ('blk.0.ffn_down_exps.weight', 229376): 'ab9d0d9d7a46765c7d413950f65b4f6ef91ef58b41a61b4f06fb05b9e51e1dce',
    ('blk.0.ffn_down_exps.weight', 245760): '652bef4a96d91e304750d0aadae4b108c0402bd8130465f6a2c2e5265dc864ed',
    ('blk.0.ffn_down_exps.weight', 253952): '1e124719bc9325120d15e36a9f0cfaf0b0219281d109d0dcc89a4fea31d1633c',
    ('blk.0.ffn_down_exps.weight', 262144): '524c848cf5e32b6ac07a9452d2396e707a823566c42ac33443d5ffd6eb58c101',
    ('blk.0.ffn_down_exps.weight', 294912): '7d3c4fad0f4f735509cb48b1a0bab000aa7b9583db37a5defafe7acea0a2300b',
    ('blk.0.ffn_down_exps.weight', 309248): 'f743e70aeaa63d7c3807dedbc7667a8c4e6013965859ebd5733c49b4a5dc4376',
    ('blk.0.ffn_down_exps.weight', 350208): 'bf0606872fe6d05a201681b9d870625ec530709b9e261ec85d407b3b4fd9309c',
    ('blk.0.ffn_down_exps.weight', 352256): '515529717b055e357d2bfbf60c5cb6c6e0f3b7255053857d65dcbbf7b8e2756a',
    ('blk.0.ffn_down_exps.weight', 370688): 'a97c200c8e76fb2acf0df82166d017077aa73154b37374348db9ff3ff5e166c0',
    ('blk.0.ffn_down_exps.weight', 382976): 'b876d24903a606aae9e952c81fc27a93f2980892d47f385493aa1ab314df8514',
    ('blk.0.ffn_down_exps.weight', 385024): 'c9d9a722510bc80b37728f6aef74e9163282ec73cbd2c784c1699d020b4ac0da',
    ('blk.0.ffn_down_exps.weight', 393216): 'b132c56fcf099a4bd5ab026f85ca34862e15ee2a6ee660a19fa2724b6e718604',
    ('blk.0.ffn_down_exps.weight', 407552): '7b6910b0adef818f36bed9d81290014183b4a5e852104c4b7b9f6efcf22df737',
    ('blk.0.ffn_down_exps.weight', 409600): '181fe5b74f9c70b29cb015cbb2a498ed2118060f02b1d9f147c0368849bb7f95',
    ('blk.0.ffn_down_exps.weight', 421888): '569caf42ea85b12541dc5cbe80de5e86d2a2d13371b4c77f3e90888a601b3939',
    ('blk.0.ffn_down_exps.weight', 454656): '084196b8a48ab81fe9d9148d97f0b616f49ac6ccd1346f1561d3682a860db73b',
    ('blk.0.ffn_down_exps.weight', 462848): '9a2d9898b139671b3a90e1cdd62b92bdde71881e959ffa9d04fb817cacfec09f',
    ('blk.0.ffn_down_exps.weight', 473088): '0838ac79d70e0bc986368ab03995a9b916a22e68e7c3aa394aa4e0ffb6e45a3d',
    ('blk.0.ffn_down_exps.weight', 479232): 'fd131ea8d69a818d1990b65ecf5bbfe832c76bc474f3cbf1d2e60dd12e8f7038',
    ('blk.0.ffn_down_exps.weight', 487424): '43bde166bd585be57e11c0cda6bbca0c7272605302ca0e96b5f89d50c96fee2b',
    ('blk.0.ffn_down_exps.weight', 505856): '40b6dc73e732f64cc28f6f5062186f6c98d3afd7644ba4edb96dbc4b49865cee',
    ('blk.0.ffn_gate_exps.weight', 5632): 'fa3015a6f47a6e2d772ee23007f3a21e66b394b05c179bd6f851c44161d93f46',
    ('blk.0.ffn_gate_exps.weight', 6656): 'd27c25c1f29c3dff321ca7e1860df42e05b894e7fae83fbf8c3e37ce8211f4f2',
    ('blk.0.ffn_gate_exps.weight', 12288): '08e98b86bdd661533a25561fae69560a8903b5a75700ac15ddc101b724fba1a3',
    ('blk.0.ffn_gate_exps.weight', 15360): '45f12657bdab6d247c6da757b7259984e2025d6beafe3d986ceb6f1ed183494a',
    ('blk.0.ffn_gate_exps.weight', 15872): '014233464312393d3ab426309388e7f5848d43ef3434879e7804933f35490de3',
    ('blk.0.ffn_gate_exps.weight', 22016): 'ac3f2fb47c360b127fc5309415ecd59d985bb127bca5c98c7b6e0755fd97392c',
    ('blk.0.ffn_gate_exps.weight', 28160): '5054d339e37ec0e4f7ae038786fa47eabc9957129d7a7e152ccfcaed3609abe5',
    ('blk.0.ffn_gate_exps.weight', 28672): '2e0c9e083b111294737a18795fceeaf7d23a14df45e7dcecc85c72e4d4883eec',
    ('blk.0.ffn_gate_exps.weight', 29184): 'b3d98c7072d09988345ab98a16acee9b2c2eae6377a10cc55933777dbae1a7a9',
    ('blk.0.ffn_gate_exps.weight', 35840): '621d008434b778c42a1f8b8a0b71f94b5139b1ada82556a7a407e80db268b2e5',
    ('blk.0.ffn_gate_exps.weight', 40960): 'caed763c2ec64cde1475fa2a929431c30e84aac0234476f93d153b014c40d89c',
    ('blk.0.ffn_gate_exps.weight', 47104): '53343724641dfd440006eb9e384f6c534e4f4995f4ae65e1c171c3b10a3bd517',
    ('blk.0.ffn_gate_exps.weight', 49152): '3e03759c9aaa810cf95aad01efbe0b4e2494ef97c0280ccb19ab57842128639e',
    ('blk.0.ffn_gate_exps.weight', 54272): '5aeec2d42a4f9f2a460941e045045b2f4478ce2c8e1619e4f71215bbad38208b',
    ('blk.0.ffn_gate_exps.weight', 54784): 'a24c9d9f01ae95608306bd2bfea80eea57c9b3543f9e27ba3fb54110683186c1',
    ('blk.0.ffn_gate_exps.weight', 57344): '007e48c05b22310877335af54d2c4d2d1062a1031a54d92548c36dd3f392afff',
    ('blk.0.ffn_gate_exps.weight', 61440): '3ed823cb7e1c09ef3958722a947f1d9f8e65add10df10257dc9b3542cce0289f',
    ('blk.0.ffn_gate_exps.weight', 63488): '2d0e5252a6dc25a1d877ab2f362989b000097dfbfe64176e93eb51b0b142d41a',
    ('blk.0.ffn_gate_exps.weight', 65536): '22baf9086135f1fd7a4de82675492dbee3ca272893e5e0cc966f89b7feb38cd2',
    ('blk.0.ffn_gate_exps.weight', 73728): 'ecb426a53b6c9e613ccc3e7b27817090aa6761b4a99b9a15d3feeb238944ba9c',
    ('blk.0.ffn_gate_exps.weight', 77312): 'b8e00ab0afb1d7f4a592898db6201083887a5304db5b6eaa98f78ffdd2423288',
    ('blk.0.ffn_gate_exps.weight', 87552): 'b875d35260f377df4d20b4863728cdfd887f7d1f39e0a1317d723523f0905a6a',
    ('blk.0.ffn_gate_exps.weight', 88064): 'ce1c8ab6d321123f082fe4bdcaad8547556621c4cf5426e4870356c63b38b962',
    ('blk.0.ffn_gate_exps.weight', 92672): '0376a3afa9df5dd12da1dd2bd2195e517e5d9f425c1490714966c2f94176c779',
    ('blk.0.ffn_gate_exps.weight', 95744): '32c2f68b2f47ba7b085e33a690ec3cc67c35ac648648465b3be9efce029bfe7c',
    ('blk.0.ffn_gate_exps.weight', 96256): 'a01149cacbd5516e55a63a9e6d29d34696b580e9423f839df78d28ee7c332959',
    ('blk.0.ffn_gate_exps.weight', 98304): '4e91e55d6a7af7782ba2d0ff8a7f2f3b3fa5591b92894cf96eba4dc95f457b1a',
    ('blk.0.ffn_gate_exps.weight', 101888): '62dc4fc086cd51bbb6ffba5330a7ae98e825325147430fc78fd59549c4bbdd0e',
    ('blk.0.ffn_gate_exps.weight', 102400): 'bb23c36be2210f7e9b65687ef411ed09d6a3c8add1f13002acb690929537cae3',
    ('blk.0.ffn_gate_exps.weight', 105472): '68c2ae4aef62301d9541625381e664688acc8cbdb8f2cff7c8baba113fa3541c',
    ('blk.0.ffn_gate_exps.weight', 113664): '4dc005f0c91e0c2355c73eeba0539740679a02f7802c418ba1e1b5b47aebe104',
    ('blk.0.ffn_gate_exps.weight', 115712): 'cefee35ac8750fbc6a7beb66442235716b977337d87b663664845a6808a1dc6a',
    ('blk.0.ffn_gate_exps.weight', 118272): 'bf9ee55855dbbe29035ce3c3ab1dd7098ac95523ba34691c26a26e8a12c7db24',
    ('blk.0.ffn_gate_exps.weight', 119808): '79158f321d44bb20a3ec447a0d4add34b2f49a19aadda6d9d29c937fa3d93d82',
    ('blk.0.ffn_gate_exps.weight', 121856): '70bc05db19d6107bc4b3d78306e06cbbee863f5871328b31a03b3a4a965affa9',
    ('blk.0.ffn_gate_exps.weight', 126464): '2c93a3063c438efdc65331ef4de21cafc032a280634717eb6d2d06fc3422f68c',
    ('blk.0.ffn_up_exps.weight', 5632): 'cbaded2777059a47a6b25125ba201e7446cefffd905e2acdecec0cc4320533cd',
    ('blk.0.ffn_up_exps.weight', 6656): 'cbb03043935461a6b2bd86e4cc6884f98823f99c4ad0722dee992d197beac503',
    ('blk.0.ffn_up_exps.weight', 12288): 'f7dee026179f4a7a88f676084c53b67dc08d198240686bf5285bc9e8b0178587',
    ('blk.0.ffn_up_exps.weight', 15360): 'e557dc6bb71907f34015b93cdfb09044b7f54762f8478f9f4fc160dea18999ab',
    ('blk.0.ffn_up_exps.weight', 15872): '79fbda298516d0766b678ff435cd326be87f0d9562b5d43dc19462a9edd95f89',
    ('blk.0.ffn_up_exps.weight', 22016): '941dfa8f70ef8d92e83002b27b0ac3962e54254d4f2e481835ae28a9c8adb0e2',
    ('blk.0.ffn_up_exps.weight', 28160): '78933a1b85cb7b7b7d2a8db6f83f18495ff784301648a65ba0f9d71a2d50a609',
    ('blk.0.ffn_up_exps.weight', 28672): 'fa38bd5520f8bfd0135d4d932d1b9952042fc76463f8b763a13b52372a44a217',
    ('blk.0.ffn_up_exps.weight', 29184): 'ad6adbfdec8636b9cb1e5283c0423dea7fccb248d61e801af688c45ab0d8f971',
    ('blk.0.ffn_up_exps.weight', 35840): 'eacddf9d2788e6c2cb317a43a52afeecdc6384cbefc7822cbb85e235de6f37bb',
    ('blk.0.ffn_up_exps.weight', 40960): 'dd96eff7dc9808fef956c8603bddf413ad0ec60cb64fc8a38d69e14ad9716717',
    ('blk.0.ffn_up_exps.weight', 47104): '8daf894b58393a47ff4a045433cbbc387008652cfbc246b7472bb0435d59dd39',
    ('blk.0.ffn_up_exps.weight', 49152): '182c591479732af27a25471e66c75b074d029523e9754e65c73a7425b0f40a04',
    ('blk.0.ffn_up_exps.weight', 54272): '1d925aed8ef719b641b1e9eb24d16982725d318a9e1a1adad9b6b6bbf88ff63a',
    ('blk.0.ffn_up_exps.weight', 54784): 'fc1373cd77b48bc7fedda56712ed279e52a82db2059b895a82699f2ed054f06e',
    ('blk.0.ffn_up_exps.weight', 57344): '55fc3016f2ba78defd91472fb404ee82061472254e613e1f86af2047fa993f56',
    ('blk.0.ffn_up_exps.weight', 61440): '53d1b8c800348f34e58c5256d3421a5b3e5d5417cbf1c63c28d0f31f2bc0b164',
    ('blk.0.ffn_up_exps.weight', 63488): '6f90a3520f8fb8fb53b939cb9c5b48e812a999a49a995182374bc730b7d5efb7',
    ('blk.0.ffn_up_exps.weight', 65536): '41a9df8680c84fbb56904f694867508c88d627822e82c6250d357d8fcbd66b19',
    ('blk.0.ffn_up_exps.weight', 73728): '9f3d3bb9d1cf72784dae0127a233bb553f15f90f96650c31b48aa3d031ba5660',
    ('blk.0.ffn_up_exps.weight', 77312): 'ccf81e0b9b7ba0ab65ef0eb56a7a8013bdb12ab35ba9b19fa8851e51c4059201',
    ('blk.0.ffn_up_exps.weight', 87552): '52b644606fbe9e1067d94d69feffb7dcb053c6b086a3edb347a7c272e2d028d9',
    ('blk.0.ffn_up_exps.weight', 88064): 'cf408ca609f3ca2bb80e4e9434296c49d857cab9af7bbebfb0f0059c7a690b79',
    ('blk.0.ffn_up_exps.weight', 92672): '15b356890b0aa03d3603ec2b8ca13e4f4aa69fb73808d08431c6d0f7aa496fc9',
    ('blk.0.ffn_up_exps.weight', 95744): '5559c231fd6a4ab8f5c17e9679287be5a49019efe44c111e6ac9f3bf8b5bb510',
    ('blk.0.ffn_up_exps.weight', 96256): 'd8486947bafc57e3afeb600b349514b1f1844809b38f85e92b443650ac3e030c',
    ('blk.0.ffn_up_exps.weight', 98304): '3cd0307f2b4e2c1d0a216dd4299b664cdacdbe7d9212aa23a7ba62cae4ad15fb',
    ('blk.0.ffn_up_exps.weight', 101888): '34f47de2d2754037fa2a14893574591d1f1be5bd11c5fd28c3e5502b682d981a',
    ('blk.0.ffn_up_exps.weight', 102400): '6871504fa8542b5616ee9c575c601b705e8eb7e9d480ed170df6f61f58214407',
    ('blk.0.ffn_up_exps.weight', 105472): '5e283d92a0770fa7b3cd1a13227aa707a5ccdd5922f7748e35a20ce8b39ff794',
    ('blk.0.ffn_up_exps.weight', 113664): '76f44f6711a7ab65738cd41063b5b6a64f908856517de63ee2ad27bfd2409fd7',
    ('blk.0.ffn_up_exps.weight', 115712): 'e1f7eabd85512c44cbbbfc32c618d969064e36b762f23d7c843c74f2d47392f9',
    ('blk.0.ffn_up_exps.weight', 118272): '0b947d8a4954e780fdc0f98c081fd70b89e495b7274969181b3773dde324d991',
    ('blk.0.ffn_up_exps.weight', 119808): '5aadff037e18bc62706f5ff3f7252e2856c80a8e4731e45708e366032b4c3a4e',
    ('blk.0.ffn_up_exps.weight', 121856): 'a78b3ed71f19eb2a28c28ad895c177546867744009a3f4180481993dfb7ddd16',
    ('blk.0.ffn_up_exps.weight', 126464): '50c0f42df8db06cb1aae3ca3e6c7b3a2c78e21046f4eb27214ffafaf02ae7376',
    ('blk.0.post_attention_norm.weight', 0): 'b22b5501c496a7a4fa185022fd42cc59309ffc0334119ab09935f4f260e650fa',
    ('token_embd.weight', 314): 'af3664d5d6e1cbaa33a88e41517f755adba93be09ad2226cc92e0be3d6111dea',
    ('token_embd.weight', 760): '1735dd01c3e11ebdbd46bde7a2e536aa9dc2127c4843c88791f6e78630844a69',
    ('token_embd.weight', 2010): 'e1f5ccc75c7920a8781ca43c3f60cfc03e5cfa3ec37c74dc973d2a895da7b5a9',
    ('token_embd.weight', 4138): 'ed52a3c766042e084159f1d3efd5bcec735013befcf1faf9b933436fde8f03a3',
    ('token_embd.weight', 6511): '8ccb59a5143b73e67305d04d69457ae3ea023128313d390f8a8488435b46b915',
}


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('output',type=Path)
    args=p.parse_args()
    args.output.mkdir()
    model=args.output/'range-backed.gguf'
    prefix=FETCH(0,SOURCE['PREFIX_BYTES'])
    VERIFY(prefix,SOURCE['PREFIX_SHA'],'GGUF header')
    with model.open('xb') as f:
        f.write(prefix); f.truncate(SOURCE['FILE_BYTES'])
    reader=GGUFReader(model)
    if reader.data_offset>len(prefix) or reader.fields['general.architecture'].contents()!='qwen35moe':
        raise ValueError('unexpected manifest')
    tensors={t.name:t for t in reader.tensors}
    eps=reader.fields['qwen35moe.attention.layer_norm_rms_epsilon'].contents()
    emb=tensors['token_embd.weight']
    if list(emb.shape) != [2048,248320]:
        raise ValueError('unexpected packed embedding shape')
    token_field=reader.fields['tokenizer.ggml.tokens']
    expected_labels=set(sum((list(x) for x in EMBEDDING_CASES),[]))
    token_ids={}
    for i,j in enumerate(token_field.data):
        label=token_field.parts[j].tobytes().decode('utf-8')
        if label in expected_labels:
            if label in token_ids: raise ValueError('ambiguous token label')
            token_ids[label]=i
    sequences=[[token_ids[x] for x in labels] for labels in EMBEDDING_CASES]
    if sequences != [[760,6511,314],[2010,4138]]:
        raise ValueError('token IDs differ from pinned GGUF')
    norm_keys=['blk.0.attn_norm.weight','blk.0.post_attention_norm.weight']
    mixer_requests=[('blk.0.'+suffix,0,None) for suffix in MIXER['GDN']]
    fixed = mixer_requests + [(n,0,1) for n in norm_keys]
    fixed += [('token_embd.weight',i,1) for seq in sequences for i in seq]
    fixed += [('blk.0.ffn_gate_inp.weight',0,256)]
    fixed += [('blk.0.'+n,start,rows) for n,start,rows in SHARED]
    coverage={}
    def acquire(req):
        name,first,count=req
        t=tensors[name]
        if count is None: count=int(np.prod(t.shape[1:],dtype=np.int64))
        begin,n_bytes,cols,stride=SOURCE['row_range'](t,first,count)
        data=FETCH(begin,n_bytes)
        key=name,first
        digest=(MIXER['PINS'][name] if req in mixer_requests else PINS.get(key) or SOURCE['MOE_PINS'].get(key))
        if digest is None: raise ValueError(f'no pinned evidence for requested tensor rows {key}')
        VERIFY(data,digest,str(key))
        mat=MATRIX(t,data,count,cols,stride).astype(np.float64)
        return key,begin,data,mat
    def install(output,item):
        key,begin,data,mat=item
        output.seek(begin); output.write(data)
        coverage[key]=(begin,begin+len(data))
        return (key,mat)
    with ThreadPoolExecutor(5) as pool, model.open('r+b') as f:
        weights=dict(install(f,item) for item in pool.map(acquire,fixed))
        mixer={name:weights.pop((name,first)) for name,first,_ in mixer_requests}
        pre,post=(weights[(key,0)][0] for key in norm_keys)
        router=weights[('blk.0.ffn_gate_inp.weight',0)]
        cases=[]; experts=set()
        for ids in sequences:
            emb=np.asarray([weights[('token_embd.weight',i)][0] for i in ids])
            norm=RMS(emb,pre,eps)
            mixed=RECURRENCE(norm,mixer,eps)
            residual=emb+np.asarray(mixed['output'])
            normalized=RMS(residual,post,eps)
            logits=normalized @ router.T
            rank=np.argsort(-logits,axis=1,kind='stable')
            ordered=np.take_along_axis(logits,rank,axis=1)
            margins=ordered[:,7]-ordered[:,8]
            if min(margins)<1e-4: raise ValueError(f'expert margin too small: {margins}')
            rank=rank[:,:8]
            experts.update(rank.ravel().tolist())
            cases.append((ids,emb,norm,mixed,residual,normalized,logits,rank,margins))
        del mixer
        reqs=[('blk.0.'+name,expert*rows,rows) for expert in sorted(experts) for name,rows in ROUTED]
        # Keep the independence of FP64 oracle while bounding resident expert FP32 row copies.
        for item in pool.map(acquire,reqs):
            key,mat=install(f,item)
            weights[key]=mat.astype(np.float32)
        def expert(keys,x):
            wg,wu,wd=(weights[key] for key in keys)
            return wd @ (SILU(wg @ x)*(wu @ x))
        result=[]
        max_denied=0
        for ids,emb,norm,mixed,residual,normalized,logits,ranks,margins in cases:
            steps=[]
            for t,x in enumerate(normalized):
                route=list(map(int,ranks[t]))
                chosen=logits[t,route]
                prob=np.exp(chosen-max(chosen)); prob/=prob.sum()
                shared_gate=float(SIGMOID(weights[('blk.0.ffn_gate_inp_shexp.weight',0)][0] @ x))
                values=shared_gate*expert([('blk.0.'+n,0) for n,_,_ in SHARED[:3]],x)
                for i,p in zip(route,prob):
                    values+=p*expert([('blk.0.'+n,i*r) for n,r in ROUTED],x)
                # Deny an actual selected expert matrix on the retry scenario.
                denied=coverage[('blk.0.ffn_down_exps.weight',route[-1]*2048)]
                max_denied=max(max_denied,denied[1]-denied[0])
                steps.append(dict(embedding=emb[t].tolist(),norm=norm[t].tolist(),mixer=mixed['output'][t],
                                  residual=residual[t].tolist(),pre_moe=x.tolist(),logits=logits[t].tolist(),
                                  expert_ids=route,expert_weights=prob.tolist(),shared_gate=shared_gate,
                                  moe=values.tolist(),output=(values+residual[t]).tolist(),margin=float(margins[t]),
                                  denied=denied))
            print('token ids',ids, 'routes', ranks.tolist(),'minimum margin',float(min(margins)),flush=True)
            result.append(dict(ids=ids,steps=steps))
    with (args.output/'oracle.json').open('x',encoding='utf-8') as f:
        json.dump(dict(coverage=list(coverage.values()),cases=result),f,separators=(',',':'),allow_nan=False)
    print('First block proof:',len(experts),'unique experts;',len(coverage),'ranges;',
          sum(b-a for a,b in coverage.values()),'bytes without prefix;', 'largest denied span',max_denied,flush=True)


if __name__=='__main__':
    main()
