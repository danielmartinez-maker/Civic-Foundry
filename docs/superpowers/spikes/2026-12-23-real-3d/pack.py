import base64,gzip,re
js=open('out/view3d.js').read()
js=re.sub(r"module_or_path = new URL\([^)]*\);","throw new Error('no module');",js)
js=re.sub(r"^export \{.*$","",js,flags=re.M).replace("export class","class").replace("export function","function").replace("export default __wbg_init;","")
js+="\nconst init=__wbg_init;\n"
p=open('page.html').read()
b=lambda d:base64.b64encode(d).decode()
import os
d=gzip.compress(open('data.bin','rb').read(),9)
p=p.replace("/*MODULE*/",js.replace("</script","<\\/script")).replace("/*WASM*/",b(open('out/view3d_bg.wasm','rb').read())).replace("/*DATA*/",b(d))
open('Civic Foundry 3D test.html','w').write(p); print(len(p)/1e6,'MB')
