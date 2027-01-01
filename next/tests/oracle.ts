// Development only. Run via the existing repository's tsx, or bundle with esbuild.
import {generateVerseCode} from '../../src/services/verseGenerator';
import {parseVerseCode} from '../../src/services/verseParser';
import {writeFileSync} from 'node:fs';
const config = {contentFolderPath:'',targetVerseFileName:'managed_transactions.verse',assetFolderName:'Icons',
  infoModuleName:'IslandInfo',entitlementsModuleName:'IslandItems',pricesModuleName:'IslandPrices',
  offersModuleName:'IslandOffers',deviceClassName:'island_device',autoBackup:true,enableVerseWorkflowServer:true};
const restrictions={blockedCountryCodes:['US'],blockedPlatformFamilies:[],minimumPurchaseAge:13};
const base={id:'pass',verseKey:'vip_pass',name:'VIP "Pass" {1}',shortDescription:'VIP',description:'Access.',
  priceVBucks:500,iconTexture:'Icons.Pass'};
const pass={...base,itemType:'durable' as const,maxCount:1,autoConsume:false,
  publicIdentity:{metadataStem:'OriginalPass',priceStem:'historic',offerStem:'legacy',entitlementStem:'issued'},
  flags:{paidRandomItem:false,paidRandomItemOdds:'',paidArea:true,consequentialToGameplay:true},
  triggers:{generateTriggerBinding:true,generateButtonBinding:true,generateSuccessTriggerBinding:true},
  alternateOffers:[{...base,id:'alt',verseKey:'pass_alt',name:'Alternate',priceVBucks:400,restrictions}]};
const box={...pass,id:'box',verseKey:'box',publicIdentity:undefined,alternateOffers:[],name:'Box',durationDescription:'One use',
  itemType:'consumable' as const,maxCount:10,flags:{...pass.flags,paidRandomItem:true,paidRandomItemOdds:'A 75%, B 25%'}};
const bundle={...base,id:'kit',verseKey:'starter_kit',name:'Kit',items:[{entitlementId:'pass',offerVerseKey:'pass_alt',quantity:1},{entitlementId:'box',quantity:2}]};
const code=generateVerseCode([pass,box],[bundle],config);
const parsed=parseVerseCode(code);
if(!parsed.managed)throw Error(parsed.error);
const data=JSON.parse(Buffer.from(code.split('\n').filter(l=>l.startsWith('# UEM_DATA ')).map(l=>l.slice(11)).join(''),'base64').toString());
const start=code.indexOf('IslandInfo<public> := module:');
const end=code.indexOf('\n# Generated editable metadata',start);
if(start<0||end<start)throw Error('Missing generated modules');
writeFileSync('tests/catalog.json',JSON.stringify(data,null,2)+'\n');
writeFileSync('tests/static.golden',code.slice(start,end)+'\n');

const runtime={priceBehavior:'runtime' as const};
const priced={...pass,dynamicOffer:runtime,publicIdentity:{...pass.publicIdentity,apiStem:'LegacyPass'},
 alternateOffers:pass.alternateOffers.map(a=>({...a,dynamicOffer:runtime}))};
const mixed={...bundle,dynamicOffer:runtime,items:[bundle.items[0],{entitlementId:'box',quantity:1,quantityBehavior:'runtime' as const}]};
const fill={...bundle,id:'fill',verseKey:'restock',items:[{entitlementId:'box',quantity:1,quantityBehavior:'fill-to-max' as const}]};
const quantity={...mixed,id:'quantity',verseKey:'amount',dynamicOffer:undefined};
const priceOnly={...bundle,id:'special',verseKey:'special',dynamicOffer:runtime};
const dynamic=generateVerseCode([priced,box],[mixed,fill,quantity,priceOnly],config,{allOffers:[],focused:[]});
if(!parseVerseCode(dynamic).managed)throw Error('Invalid dynamic fixture');
writeFileSync('tests/dynamic.fixture',dynamic);
writeFileSync('tests/static.fixture',code);
const stores=generateVerseCode([{...pass,triggers:{...pass.triggers,generateOwnershipConfirmedTriggerBinding:true}},{...box,autoConsume:true}],[bundle],{...config,generateStorefrontBinding:true},{
 allOffers:[{entitlementId:'pass'},{bundleId:'kit'}],
 focused:[{id:'specials',verseKey:'specials',name:'Specials {1}',entries:[{entitlementId:'pass',offerVerseKey:'pass_alt'},{bundleId:'kit'}],generateTriggerBinding:true}]
});
writeFileSync('tests/storefront.fixture',stores);
