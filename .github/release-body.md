### 2026-12-13

### Chores
+ .devcontainer updated, [026a79803b36c1e33f71b90d70b82586a70f7546], [95071c7b9952a1bbec8b3d037068e057474a1b85] 
+ dependencies updated, [b968209ecb727700f3e38a8ec64d494a4545ac1b], [89204637e9ad20d593ce3012eff93f6272f781f9]
+ Example containers updated, [c880351b1e668f572c48d32e04e441ad881735bd], [6932fcb5863f4879e0beb4e04a0016f01be740d3]
+ Rust version bump to 1.97.0, [06862027e208611edcbcd1d143c5d05348ee20c6]

### Features
+ Abridged logs on first read. Defaults to 25000 lines, changeable via `-l` CLI argument, or `log_length` in config file, 0 for unlimited (prior behaviour), for containers excessive lines of logs, which will vastly reduce memory usage, [b1b0b9587bbb65804864565a64bca0383cf32f88], [4a88e2cf5dce9a16bbf4d7804bb313443c994a8c]
+ SSH Docker host tunneling, connect to a remote machine via `--host ssh://[user@]host[:port][/remote/socket]`, merges #91, thanks [paolo-moldovan](https://github.com/paolo-moldovan), [f82527f1a7643fa6066776775028b21aab709e70]
+ toggle visibility of stopped containers, `show_stopped` config value & `toggle_show_stopped` keymap entry, merges #99, thanks [jonas-grgt](https://github.com/jonas-grgt), [653c13f983ac150909ed6aee45865fac73ff42bb]
+ read only mode, `--read-only` / `--ro` cli arguments, or `read_only` config setting, closes #88, [602bafa3543e24e7f5b7f2e33d3720aadfa7551c]
+ use crossfire for rx/tx, [04692b9828e50f554aa6b6df5255b10028897e9a]

### Fixes
+ cpu sort, closes #94, [523bc6cae78a3682c17704c2dfc15bc0626cf1db]
+ Fix Windows help panel snapshot assertions, closes #95, merges #100, thanks [MingYang Lu](https://github.com/2836048681), [ed4df248c009932790b5eea39a842a6f9dddb527]
+ only show "show stopped" when a container is stopped, [8ff1b2c021cc2d6dcd5a814210b7f81e1f12be90]
+ bandwidth speed units, [162a97f91fbc53e781bf9a0ca100fa3fcb407e98]
+ config `log_section_height_increase` typo, [d482853e85d8ea3f921379eb6fb0a4944fd72300]
+ don't clear screen on exit, [ed0de1b974b54aa31ea7cab6fcf6bf7396b69323]
+ logs panel reopen when hidden, [7876cd7fed03baa16d05dea5bdad7aa274bb34ec]
+ toggle containers at any time, [560425fc0d94e5c5098a7d1d9449398bf93dadee]
+ typos, [9da5b873d50fe2794afb1baa5c0ad3cebc526734]
+ update_keymap inspect key, [930dd6ca0ab44129df967a05809f839b6d9ee688]
+ update_summaries early return, [b950dbbbe5ee7bd6d5aace25b9cfea6e8104a5cd]
+ use hashmap of size 1 for inspect tests, [0111de84a55ace8e998bb1f0ab8386a4ae0c23b4]
+ Combine all interfaces for rx/tx, [a22bb8498480b047ca3463af9c19870cd0088b76]
+ `-c` remove auto bg colourise, [c0ff2899196d47429341efd4585fad766792ae3c]
+ Don't clear terminal when using exec mode, [074639d7af28c084b02ad4e1a51c6a693e6dad53]
+ Saturating to stop overflow errors (pointless?), [4030107fd1461ce62755da5d504f9ec172574409]
+ Docker network typo, [a37a9ef35f0dd3227e791f4f411ae14177aa72e4]

### Refactors
+ DrawFrame lock app_data & gui_state, FrameData minimized, [541862a143e4d9f9f471982d2c3a5a4a58c283e5], [4fc02f0e7342261911fe1d91230f5b79c1f8b444]
+ empty line removed, [8b4ffe2adad37d07cb36cc25fed56abf3f95c544]
+ get_container_name_by_id remove mut, [997689ecdde5e9133ac99908474faae1c3eb933c]
+ get_containers_read_only, [33e0796c0dac2fa1337ce775eef83ddff453bf92]
+ panel intersection, [ff2f62497daaa0874056e0610a9b174590fc8f47]
+ reduce logs state size using ListState offsets, [1669e0fd0b0379224c3c56e6c06794f695d7aada]
+ should_run single lock, [9b6dcc676ed28c3398c3e99a69c769c0c8fba5d1]
+ space removed, [e473a063e40704f5ad315336a1e12141ad363fdf]
+ duplicate merge_args code removed, [508f05ff64244e2d2ed9440c6f5e0551757eeb0b]
+ text search on update, [f15b791c91d9cd8ba6c0a78950740eef1fda67c6]
+ InputHandler docker update on container scroll only, [45b74049717e9f26e65b11b5e44b386e54b1caef]
+ bandwidthstat max, [f0eb4f378dd8f16e08614e30460dd98c23949b05]

see <a href='https://github.com/mrjackwills/oxker/blob/main/CHANGELOG.md'>CHANGELOG.md</a> for more details
