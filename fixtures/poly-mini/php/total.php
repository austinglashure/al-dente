<?php
function total($xs) {
    return array_sum(tidy($xs));
}

function tidy($xs) {
    return $xs;
}
