Basically just wanted to try something (to realize something)


What it does ? Offloads serialized data onto a disk.
To keep consistent data type, it uses rkyv internally and serializes all the incoming data.
First it loads them into a memory and if they exceed a certain threshold, it offloads them onto a disk.
When data is requested, it first checks the memory and if not found, it loads from the disk.