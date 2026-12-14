local a=1; local b=2
if ready then a=3; b=4; return a+b end
local callbacks = { run = function() a(); b() end, count = 2 }
local t={{ key -- key note
= 1 }}
return t
