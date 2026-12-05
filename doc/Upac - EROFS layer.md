/
├── usr/ — точка монтирования неизменямого образа
├── pkg/ — точка монтирования базы данных
├── bin -> usr/bin
├── sbin -> usr/bin
├── lib -> usr/lib/<triplex> - ссылка на выбранную архитектурную папку внутри usr/lib
├── lib64 -> usr/lib/<triplex> - ссылка на выбранную архитектурную папку внутри usr/lib
├── etc/ — overlayfs: lower usr/share/factory/etc/
│   └── upper -> /state/deploy/<digest>/etc/upper, work …/etc/work
├── var/ -> на разделе на запись; дерево и права — из factory/var, возможно overlayfs
├── home/  root/  srv/ — по спеке UAPI.9
├── tmp/   run/ — tmpfs по спеке
├── boot/  efi/ — разделы загрузки по спеке
├── dev/   proc/   sys/ — монтирует ядро (devtmpfs, proc, sysfs, cgroup2 в sys/fs/cgroup)
├── state/ — наш каталог: раздел на запись/
│   └── deploy/<digest>/etc/{upper,work}
└── .hidden — почти все симлинки для совместимости скрыты