# Kenney Prototype Kit models

The crate, figurine, and texture come from [Kenney's Prototype Kit](https://kenney.nl/assets/prototype-kit)
version 1.0, distributed under CC0. The original [license](License.txt) is included.
The files were taken from `Models/GLB format/` in
[Kenney's OpenGameArt upload](https://opengameart.org/content/prototype-kit).

The bundled GLBs have an identity base-color UV declaration removed so Tua can
import them. The color map is unchanged and the license text is preserved. To reproduce the files,
run these commands from the courtyard project directory with the original ZIP.

```sh
python3 tools/prepare_kenney.py /path/to/kenney_prototype-kit.zip crate-color
python3 tools/prepare_kenney.py /path/to/kenney_prototype-kit.zip figurine
```
