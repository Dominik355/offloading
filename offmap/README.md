### Not precise benchmark in any sense

#### debug mode
```
--- INSERTION BENCHMARK ---
Starting insertion benchmark with 20000000 objects...


    INSERTION
        Time taken:             158.22s
        Total objects inserted: 20000000
        Insert rate:            126402.51987666453 objects/sec
        Avg insert duration:    0.0000079112346888


--- RANDOM RETRIEVAL BENCHMARK ---
Starting retrieval benchmark with 20000000 objects...


    RETRIEVAL
        Time taken:              12.98s
        Total objects retrieved: 20000000
        found:                   20000000
        Get rate:                126402.51987666453 objects/sec
        Avg get duration:        0.0000079112346888


Benchmark complete
File count: 10
Total offloaded size: 21474836480 bytes
Dropping the map took: 6.29393358s
```

#### release mode
```
--- INSERTION BENCHMARK ---
Starting insertion benchmark with 20000000 objects...


    INSERTION
        Time taken:             52.34s
        Total objects inserted: 20000000
        Insert rate:            382089.8257193136 objects/sec
        Avg insert duration:    0.00000261718562675


--- RANDOM RETRIEVAL BENCHMARK ---
Starting retrieval benchmark with 20000000 objects...


    RETRIEVAL
        Time taken:              6.94s
        Total objects retrieved: 20000000
        found:                   20000000
        Get rate:                382089.8257193136 objects/sec
        Avg get duration:        0.00000261718562675


Benchmark complete
File count: 10
Total offloaded size: 21474836480 bytes
Dropping the map took: 4.79746008s
```