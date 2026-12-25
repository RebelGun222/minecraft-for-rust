package blocks

// Install the exact MIT upstream shapes.go + shapes_gen.go into a scratch copy,
// not into the game. block IDs alone are supplied by the independent Minestom
// export to avoid pulling in the thousands of unrelated Go runtime declarations.
import ("crypto/sha256";"encoding/binary";"encoding/json";"math";"os";"sort";"testing";"fmt")
var stateBlocks []int32
func StateBlockID(id int32) int32 { if id<0||int(id)>=len(stateBlocks){return -1};return stateBlocks[id] }
func TestFactualGolden(t *testing.T) {
    b,e:=os.ReadFile("state-to-block.json");if e!=nil {t.Fatal(e)};if e=json.Unmarshal(b,&stateBlocks);e!=nil||len(stateBlocks)!=37840{t.Fatal("state map")}
    h:=sha256.New(); put:=func(n uint64){ _=binary.Write(h,binary.LittleEndian,n) }; n:=0
    for id:=int32(0);id<37840;id++ { for ch:=0;ch<2;ch++ {
        _, hasCollision:=collisionBaseByState[id]; if ch==0 && !outlineOffsetStates[id] || ch==1 && !hasCollision{continue}
        for _,p:=range [][2]int{{0,0},{1,1},{-1,1},{-17,-16},{16,15},{3680,9568},{29999984,-29999984},{2147483647,-2147483648},{-2147483648,2147483647}} {
            var boxes []AABB
            if ch==0 {boxes=OutlineShape(id,p[0],27,p[1])}else{boxes=CollisionShapeAt(id,p[0],27,p[1])}
            rows:=make([][6]float64,len(boxes))
            for i,b:=range boxes {rows[i]=[6]float64{b.MinX,b.MinY,b.MinZ,b.MaxX,b.MaxY,b.MaxZ}}
            sort.Slice(rows,func(i,j int)bool{for k:=0;k<6;k++{if rows[i][k]!=rows[j][k]{return rows[i][k]<rows[j][k]}};return false})
            put(uint64(len(rows))); for _,row:=range rows {for _,v:=range row{put(math.Float64bits(v))}};n++
        }
    }}
    fmt.Printf("admitted positioned samples: %d; digest: %x\n",n,h.Sum(nil)); if n!=1458 {t.Fatal(n)}
}
